use std::env;
use std::io::Result;
use std::time::Duration;

use opendal::Builder;
use opendal::Operator;
use opendal::layers::LoggingInterceptor;
use opendal::layers::LoggingLayer;
use opendal::layers::MetricsLayer;
use opendal::layers::RetryEvent;
use opendal::layers::RetryLayer;
use opendal::layers::TimeoutLayer;
use opendal::services;
use reearth_flow_common::uri::{Protocol, Uri};
use tracing::debug;

#[derive(Clone, Debug)]
struct StorageLoggingInterceptor;

impl LoggingInterceptor for StorageLoggingInterceptor {
    fn log(
        &self,
        _info: &opendal::raw::ServiceInfo,
        operation: opendal::raw::Operation,
        _context: &[(&str, &str)],
        message: &str,
        error: Option<&opendal::Error>,
    ) {
        match error {
            Some(error) if error.kind() == opendal::ErrorKind::Unexpected => {
                tracing::error!(
                    %operation,
                    error_kind = %error.kind(),
                    temporary = error.is_temporary(),
                    "Storage operation failed"
                );
            }
            Some(error) => {
                tracing::warn!(
                    %operation,
                    error_kind = %error.kind(),
                    temporary = error.is_temporary(),
                    "Storage operation failed"
                );
            }
            None => tracing::debug!(%operation, event = message, "Storage operation"),
        }
    }
}

/// init_operator will init an opendal operator based on storage config.
pub(crate) fn resolve_operator(uri: &Uri) -> Result<Operator> {
    // OpenDAL's default transport feature also builds rustls' aws-lc-rs
    // provider, so the engine installs the transport itself. Its reqwest client
    // panics on first use unless a crypto provider is installed. Later calls
    // of both are no-ops.
    reearth_flow_common::tls::install_crypto_provider();
    opendal_http_transport_reqwest::install_default();
    match uri.protocol() {
        Protocol::File => build_operator(init_fs_operator(uri), false),
        Protocol::Ram => build_operator(init_memory_operator(), false),
        Protocol::Google => build_operator(init_gcs_operator(uri), true),
        Protocol::Http => build_operator(init_http_operator(uri), true),
        Protocol::Https => build_operator(init_https_operator(uri), true),
    }
}

/// `retry` adds a [`RetryLayer`]. Use it only for remote backends.
pub(crate) fn build_operator<B: Builder>(builder: B, retry: bool) -> Result<Operator> {
    let op = Operator::new(builder)?.layer(
        TimeoutLayer::new()
            // Timeout for non-IO operations such as stat, delete and list.
            .with_timeout(Duration::from_secs(30))
            // Timeout for each IO call, e.g. writing one chunk.
            .with_io_timeout(Duration::from_secs(30)),
    );
    let op = if retry {
        op.layer(
            RetryLayer::new()
                .with_jitter()
                .with_notify(|event: RetryEvent<'_>| {
                    tracing::warn!(
                        operation = %event.op,
                        error_kind = %event.err.kind(),
                        temporary = event.err.is_temporary(),
                        attempt = event.attempt,
                        retry_after_seconds = event.retry_after.as_secs_f64(),
                        "Retrying storage operation"
                    );
                }),
        )
    } else {
        op
    };
    Ok(op
        .layer(LoggingLayer::new(StorageLoggingInterceptor))
        .layer(MetricsLayer::default()))
}

/// init_fs_operator will init a opendal fs operator.
fn init_fs_operator(uri: &Uri) -> impl Builder + use<> {
    let builder = services::Fs::default();
    let root = match uri.root() {
        "" => "/",
        _ => uri.root(),
    };
    builder.root(root)
}

/// init_gcs_operator will init a opendal gcs operator.
fn init_gcs_operator(uri: &Uri) -> impl Builder + use<> {
    if let Ok(host) = env::var("STORAGE_EMULATOR_HOST") {
        let builder = services::Gcs::default().endpoint(host.as_str());
        let builder = builder.disable_vm_metadata();
        let builder = builder.disable_config_load();
        let builder = builder.skip_signature();
        return builder.bucket(uri.root());
    }
    let builder = services::Gcs::default();
    let builder = if env::var("GOOGLE_APPLICATION_CREDENTIALS").is_ok() {
        builder.disable_vm_metadata()
    } else {
        builder
    };
    builder.bucket(uri.root())
}

/// init_memory_operator will init a opendal memory operator.
fn init_memory_operator() -> impl Builder {
    services::Memory::default()
}

fn init_https_operator(uri: &Uri) -> impl Builder + use<> {
    let builder = services::Http::default();
    debug!("init_https_operator: {}", uri.root());
    builder
        .endpoint(&format!("https://{}", uri.root()))
        .root("/")
}

fn init_http_operator(uri: &Uri) -> impl Builder + use<> {
    let builder = services::Http::default();
    debug!("init_http_operator: {}", uri.root());
    builder
        .endpoint(&format!("http://{}", uri.root()))
        .root("/")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use opendal::raw::*;
    use opendal::{Capability, Error, ErrorKind, OperationContext};

    use super::*;

    #[derive(Clone, Debug, Default)]
    struct FlakyBuilder {
        attempts: Arc<AtomicUsize>,
    }

    impl Builder for FlakyBuilder {
        type Config = ();

        fn build(self) -> opendal::Result<impl Service> {
            Ok(FlakyService {
                attempts: self.attempts,
            })
        }
    }

    #[derive(Debug)]
    struct FlakyService {
        attempts: Arc<AtomicUsize>,
    }

    fn unsupported<T>() -> opendal::Result<T> {
        Err(Error::new(ErrorKind::Unsupported, "unsupported"))
    }

    impl Service for FlakyService {
        type Reader = ();
        type Writer = ();
        type Lister = ();
        type Deleter = ();
        type Copier = ();
        type Composer = ();

        fn info(&self) -> ServiceInfo {
            ServiceInfo::with_scheme("flaky")
        }

        fn capability(&self) -> Capability {
            Capability {
                stat: true,
                ..Default::default()
            }
        }

        async fn create_dir(
            &self,
            _: &OperationContext,
            _: &str,
            _: OpCreateDir,
        ) -> opendal::Result<RpCreateDir> {
            unsupported()
        }

        async fn stat(&self, _: &OperationContext, _: &str, _: OpStat) -> opendal::Result<RpStat> {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            Err(Error::new(ErrorKind::Unexpected, "stalled").set_temporary())
        }

        fn read(&self, _: &OperationContext, _: &str, _: OpRead) -> opendal::Result<()> {
            unsupported()
        }

        fn write(&self, _: &OperationContext, _: &str, _: OpWrite) -> opendal::Result<()> {
            unsupported()
        }

        fn delete(&self, _: &OperationContext) -> opendal::Result<()> {
            unsupported()
        }

        fn list(&self, _: &OperationContext, _: &str, _: OpList) -> opendal::Result<()> {
            unsupported()
        }

        fn copy(&self, _: &OperationContext, _: &str, _: &str, _: OpCopy) -> opendal::Result<()> {
            unsupported()
        }

        async fn rename(
            &self,
            _: &OperationContext,
            _: &str,
            _: &str,
            _: OpRename,
        ) -> opendal::Result<RpRename> {
            unsupported()
        }

        async fn presign(
            &self,
            _: &OperationContext,
            _: &str,
            _: OpPresign,
        ) -> opendal::Result<RpPresign> {
            unsupported()
        }
    }

    async fn stat_attempts(retry: bool) -> usize {
        let builder = FlakyBuilder::default();
        let attempts = builder.attempts.clone();
        let operator = build_operator(builder, retry).unwrap();
        operator.stat("file").await.unwrap_err();
        attempts.load(Ordering::SeqCst)
    }

    #[tokio::test(start_paused = true)]
    async fn only_retrying_operators_retry_temporary_errors() {
        assert_eq!(stat_attempts(false).await, 1);
        assert!(stat_attempts(true).await > 1);
    }
}
