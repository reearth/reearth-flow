use std::fs;
use std::future::Future;
use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt;
use futures::TryStreamExt;
use object_store::ObjectMeta;
use object_store::Result;
use reearth_flow_common::uri::Protocol;
use reearth_flow_common::uri::Uri;

use tracing::debug;

use crate::storage::Storage;
use crate::storage::format_object_store_error;

/// Runtime that drives the OpenDAL futures behind the `*_sync` methods.
static SYNC_RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .thread_name("flow-storage-sync")
        .enable_all()
        .build()
        .expect("failed to build the storage sync runtime")
});

/// Runs `fut` on [`SYNC_RUNTIME`] and blocks the calling thread until it completes.
/// It waits on a channel instead of `block_on`, so it is safe to call from inside another Tokio runtime.
fn run_sync<T, F>(fut: F) -> Result<T>
where
    F: Future<Output = Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    SYNC_RUNTIME.spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx.recv().map_err(|_| object_store::Error::Generic {
        store: "OpenDAL",
        source: "storage task stopped before completing".into(),
    })?
}

impl Storage {
    /// Synchronous access is offered only for local backends (`file://` and `ram://`).
    fn sync_operator(&self) -> Result<opendal::Operator> {
        match self.base_uri.protocol() {
            Protocol::File | Protocol::Ram => Ok(self.inner.clone()),
            protocol => Err(object_store::Error::NotSupported {
                source: format!(
                    "synchronous storage access is not supported for {}",
                    protocol.as_str_with_separator()
                )
                .into(),
            }),
        }
    }
}

impl Storage {
    /// Direct sync write to the storage backend.
    ///
    /// **Do not call this from sink code paths.** Sinks must go through
    /// [`reearth_flow_action_sink::SinkOutput::from_path`] →
    /// [`reearth_flow_action_sink::SinkOutput::write`], which routes the
    /// destination URI through `sandbox::ensure_under` against the executor
    /// context's `sandbox_root`. Calling `put_sync` directly from a sink
    /// skips that check and reintroduces an unbounded-write vulnerability:
    /// the sink could land bytes anywhere the storage backend permits
    /// (`/etc/passwd`, a sibling bucket, `..` traversal, etc.).
    ///
    /// Legitimate non-sink callers (sources reading inputs, processors
    /// staging temp files, incremental state) may use this directly.
    pub fn put_sync(&self, location: &Path, bytes: Bytes) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let p = p.to_string();
        run_sync(async move {
            op.write(&p, bytes)
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            Ok(())
        })
    }

    pub fn create_dir_sync(&self, location: &Path) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let p = if !p.ends_with('/') {
            format!("{p}/")
        } else {
            p.to_string()
        };
        let op = self.sync_operator()?;
        run_sync(async move {
            op.create_dir(&p)
                .await
                .map_err(|err| format_object_store_error(err, &p))
        })
    }

    pub fn append_sync(&self, location: &Path, bytes: Bytes) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let p = p.to_string();
        run_sync(async move {
            let mut w = op
                .writer_with(&p)
                .append(true)
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            w.write(bytes)
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            w.close()
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            Ok(())
        })
    }

    pub fn get_sync(&self, location: &Path) -> Result<Bytes> {
        match self.base_uri.protocol() {
            Protocol::Http | Protocol::Https => {
                let result = location.to_str().unwrap();
                let url = format!("{}{}", self.base_uri, result);

                // Use std::thread to avoid creating nested Tokio runtime
                // Clone URL for error reporting since it moves into closure
                let url_for_error = url.clone();
                let handle = std::thread::spawn(move || -> Result<Bytes> {
                    reearth_flow_common::tls::install_crypto_provider();
                    let client = reqwest::blocking::Client::builder()
                        .timeout(Duration::from_secs(600))
                        .build()
                        .map_err(|err| object_store::Error::Generic {
                            store: "HttpError",
                            source: Box::new(err),
                        })?;
                    let res = client
                        .get(url)
                        .send()
                        .map_err(|err| object_store::Error::Generic {
                            store: "HttpError",
                            source: Box::new(err),
                        })?
                        .error_for_status()
                        .map_err(|err| object_store::Error::Generic {
                            store: "HttpError",
                            source: format!("HTTP request failed: {err}").into(),
                        })?;

                    let status = res.status();
                    let content_length = res
                        .content_length()
                        .map(|l| {
                            let len = l as f64 / 1024_f64.powi(2);
                            format!("{len:.2} MB")
                        })
                        .unwrap_or_else(|| "unknown".to_string());
                    let buf = res.bytes().map_err(|err| {
                        let detail = format!(
                            "failed to read response body (status={status}, content_length={content_length}): {err}",
                        );
                        object_store::Error::Generic {
                            store: "HttpError",
                            source: detail.into(),
                        }
                    })?;

                    Ok(buf)
                });

                handle.join().map_err(|_| object_store::Error::Generic {
                    store: "HttpError",
                    source: Box::new(std::io::Error::other(format!(
                        "HTTP request thread panicked while fetching {url_for_error}"
                    ))),
                })?
            }
            _ => {
                let p = location.to_str().ok_or(object_store::Error::InvalidPath {
                    source: object_store::path::Error::InvalidPath {
                        path: format!("{location:?}").into(),
                    },
                })?;
                let op = self.sync_operator()?;
                let p = p.to_string();
                run_sync(async move {
                    let r = op
                        .read(&p)
                        .await
                        .map_err(|err| format_object_store_error(err, &p))?;
                    Ok(r.to_bytes())
                })
            }
        }
    }

    pub fn exists_sync(&self, location: &Path) -> Result<bool> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        fs::exists(p).map_err(|err| object_store::Error::Generic {
            store: "FileError",
            source: Box::new(err),
        })
    }

    pub fn get_range_sync(&self, location: &Path, range: Range<usize>) -> Result<Bytes> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let p = p.to_string();
        run_sync(async move {
            let bs = op
                .read_with(&p)
                .range(range.start as u64..range.end as u64)
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            Ok(bs.to_bytes())
        })
    }

    pub fn head_sync(&self, location: &Path) -> Result<ObjectMeta> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let owned = p.to_string();
        let meta = run_sync(async move {
            op.stat(&owned)
                .await
                .map_err(|err| format_object_store_error(err, &owned))
        })?;

        Ok(ObjectMeta {
            location: object_store::path::Path::parse(p)?,
            last_modified: meta
                .last_modified()
                .map(crate::storage::to_chrono)
                .unwrap_or_default(),
            size: meta.content_length(),
            e_tag: None,
            version: None,
        })
    }

    pub fn delete_sync(&self, location: &Path) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let p = p.to_string();
        run_sync(async move {
            op.delete(&p)
                .await
                .map_err(|err| format_object_store_error(err, &p))
        })
    }

    pub fn list_sync(&self, prefix: Option<&Path>, recursive: bool) -> Result<Vec<Uri>> {
        let p = prefix.ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{prefix:?}").into(),
            },
        })?;
        let path = p
            .to_str()
            .map(|v| format!("{v}/"))
            .ok_or(object_store::Error::InvalidPath {
                source: object_store::path::Error::InvalidPath {
                    path: format!("{prefix:?}").into(),
                },
            })?;
        let op = self.sync_operator()?;
        let entries = run_sync(async move {
            let ds = op
                .lister_with(&path)
                .recursive(recursive)
                .await
                .map_err(|err| format_object_store_error(err, ""))?;
            // Entries that fail to list are skipped.
            Ok(ds
                .filter_map(|entry| async move { entry.ok() })
                .collect::<Vec<_>>()
                .await)
        })?;
        let result = entries
            .iter()
            .map(|v| {
                Uri::for_test(&format!(
                    "{}/{}",
                    self.base_uri.protocol().as_str_with_separator(),
                    v.path()
                ))
            })
            .collect::<Vec<_>>();
        Ok(result)
    }

    /// Stream the contents of `location` directly into `dest` without loading
    /// the full file into memory.
    ///
    /// - **HTTP/HTTPS**: streams via `reqwest` (spawns a thread to avoid
    ///   nested-Tokio-runtime issues, same pattern as `get_sync`).
    /// - **All other backends (GCS, local, …)**: uses OpenDAL's blocking
    ///   reader so data flows in chunks directly to `dest`.
    ///
    /// On success `dest`'s file position is at the end of the written data;
    /// callers that need to read back from the beginning must seek to 0.
    pub fn stream_to_file_sync(&self, location: &Path, dest: &mut std::fs::File) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;

        match self.base_uri.protocol() {
            Protocol::Http | Protocol::Https => {
                let url = format!("{}{}", self.base_uri, p);
                let url_for_error = url.clone();
                // Clone the file handle so ownership can move into the thread.
                // Both handles share the same underlying file and offset.
                let mut dest_clone =
                    dest.try_clone().map_err(|e| object_store::Error::Generic {
                        store: "IoError",
                        source: Box::new(e),
                    })?;
                let handle = std::thread::spawn(move || -> std::io::Result<u64> {
                    reearth_flow_common::tls::install_crypto_provider();
                    let client = reqwest::blocking::Client::builder()
                        .timeout(Duration::from_secs(600))
                        .build()
                        .map_err(|e| std::io::Error::other(format!("reqwest build error: {e}")))?;
                    let mut res = client
                        .get(&url)
                        .send()
                        .map_err(|e| std::io::Error::other(format!("{e}")))?
                        .error_for_status()
                        .map_err(|e| std::io::Error::other(format!("HTTP request failed: {e}")))?;

                    let status = res.status();
                    let content_length = res
                        .content_length()
                        .map(|l| {
                            let len = l as f64 / 1024_f64.powi(2);
                            format!("{len:.2} MB")
                        })
                        .unwrap_or_else(|| "unknown".to_string());
                    debug!(
                        %url,
                        %status,
                        content_length,
                        "streaming HTTP response to file"
                    );

                    std::io::copy(&mut res, &mut dest_clone)
                });
                handle
                    .join()
                    .map_err(|_| object_store::Error::Generic {
                        store: "HttpError",
                        source: Box::new(std::io::Error::other(format!(
                            "HTTP request thread panicked while fetching {url_for_error}"
                        ))),
                    })?
                    .map_err(|e| object_store::Error::Generic {
                        store: "HttpError",
                        source: Box::new(e),
                    })?;
                Ok(())
            }
            _ => {
                let op = self.sync_operator()?;
                let p = p.to_string();
                // The clone shares `dest`'s file offset, so the caller sees the advanced position.
                let mut dest_clone =
                    dest.try_clone().map_err(|e| object_store::Error::Generic {
                        store: "IoError",
                        source: Box::new(e),
                    })?;
                run_sync(async move {
                    let reader = op
                        .reader(&p)
                        .await
                        .map_err(|err| format_object_store_error(err, &p))?;
                    let mut chunks = reader
                        .into_bytes_stream(..)
                        .await
                        .map_err(|err| format_object_store_error(err, &p))?;
                    let io_error = |e: std::io::Error| object_store::Error::Generic {
                        store: "IoError",
                        source: Box::new(e),
                    };
                    while let Some(chunk) = chunks.try_next().await.map_err(io_error)? {
                        dest_clone.write_all(&chunk).map_err(io_error)?;
                    }
                    Ok(())
                })
            }
        }
    }

    pub fn copy_sync(&self, from: &Path, to: &Path) -> Result<()> {
        let from = from.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{from:?}").into(),
            },
        })?;
        let to = to.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{to:?}").into(),
            },
        })?;
        let op = self.sync_operator()?;
        let (from, to) = (from.to_string(), to.to_string());
        run_sync(async move {
            op.copy(&from, &to)
                .await
                .map(|_| ())
                .map_err(|err| format_object_store_error(err, &from))
        })
    }
}
