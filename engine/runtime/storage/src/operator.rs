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
        Protocol::File => build_operator(init_fs_operator(uri)),
        Protocol::Ram => build_operator(init_memory_operator()),
        Protocol::Google => build_operator(init_gcs_operator(uri)),
        Protocol::Http => build_operator(init_http_operator(uri)),
        Protocol::Https => build_operator(init_https_operator(uri)),
    }
}

pub(crate) fn build_operator<B: Builder>(builder: B) -> Result<Operator> {
    let ob = Operator::new(builder)?;
    let op = ob
        .layer(
            TimeoutLayer::new()
                // Return timeout error if the operation failed to finish in
                // 10s
                .with_timeout(Duration::from_secs(30))
                // Return timeout error if the operation failed to finish in
                // 5s
                .with_io_timeout(Duration::from_secs(30)),
        )
        // Add retry
        .layer(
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
        .layer(LoggingLayer::new(StorageLoggingInterceptor))
        .layer(MetricsLayer::default());
    Ok(op)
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
