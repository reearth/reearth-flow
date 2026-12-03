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
use crate::storage::last_modified;

/// Runtime that runs the async OpenDAL calls behind the sync methods.
///
/// OpenDAL has no native blocking calls. Its `blocking::Operator` needs a Tokio
/// handle on the calling thread and panics when called from async code. The
/// sync methods are called from engine node threads (plain threads and rayon
/// pools) that have no handle, and possibly from async code, so they spawn the
/// call here and wait without entering any runtime.
static SYNC_RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("storage-sync")
        .build()
        .expect("failed to build the storage sync runtime")
});

/// Chunks [`Storage::stream_to_file_sync`] buffers between download and disk.
const STREAM_BUFFER_CHUNKS: usize = 4;

/// Runs `fut` on [`SYNC_RUNTIME`] and blocks the calling thread until it ends.
fn block_on<T, F>(fut: F) -> Result<T>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    join(SYNC_RUNTIME.spawn(fut))
}

/// Blocks the calling thread until a task on [`SYNC_RUNTIME`] ends.
fn join<T>(task: tokio::task::JoinHandle<Result<T>>) -> Result<T> {
    futures::executor::block_on(task).map_err(|err| object_store::Error::Generic {
        store: "StorageSync",
        source: Box::new(err),
    })?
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
        let op = self.inner.clone();
        let p = p.to_string();
        block_on(async move {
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
        let op = self.inner.clone();
        block_on(async move {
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
        let op = self.inner.clone();
        let p = p.to_string();
        block_on(async move {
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
                let op = self.inner.clone();
                let p = p.to_string();
                block_on(async move {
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
        let op = self.inner.clone();
        let p = p.to_string();
        block_on(async move {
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
        let op = self.inner.clone();
        let p = p.to_string();
        block_on(async move {
            let meta = op
                .stat(&p)
                .await
                .map_err(|err| format_object_store_error(err, &p))?;
            Ok(ObjectMeta {
                location: object_store::path::Path::parse(&p)?,
                last_modified: last_modified(&meta),
                size: meta.content_length(),
                e_tag: None,
                version: None,
            })
        })
    }

    pub fn delete_sync(&self, location: &Path) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let op = self.inner.clone();
        let p = p.to_string();
        block_on(async move {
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
        let op = self.inner.clone();
        let base = self.base_uri.protocol().as_str_with_separator().to_string();
        block_on(async move {
            let ds = op
                .lister_with(&path)
                .recursive(recursive)
                .await
                .map_err(|err| format_object_store_error(err, ""))?;
            let result = ds
                .filter_map(|entry| async {
                    match entry {
                        Ok(v) => Some(Uri::for_test(&format!("{base}/{}", v.path()))),
                        Err(_) => None,
                    }
                })
                .collect::<Vec<_>>()
                .await;
            Ok(result)
        })
    }

    /// Stream the contents of `location` directly into `dest` without loading
    /// the full file into memory.
    ///
    /// - **HTTP/HTTPS**: streams via `reqwest` (spawns a thread to avoid
    ///   nested-Tokio-runtime issues, same pattern as `get_sync`).
    /// - **All other backends (GCS, local, …)**: streams OpenDAL's reader so
    ///   data flows in chunks directly to `dest`.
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
                // The runtime task only reads; the calling thread writes, so a
                // slow disk never holds a runtime worker.
                let (tx, mut rx) = tokio::sync::mpsc::channel(STREAM_BUFFER_CHUNKS);
                let op = self.inner.clone();
                let p = p.to_string();
                let task = SYNC_RUNTIME.spawn(async move {
                    let reader = op
                        .reader(&p)
                        .await
                        .map_err(|err| format_object_store_error(err, &p))?;
                    let mut stream = reader
                        .into_bytes_stream(..)
                        .await
                        .map_err(|err| format_object_store_error(err, &p))?;
                    while let Some(bs) =
                        stream
                            .try_next()
                            .await
                            .map_err(|e| object_store::Error::Generic {
                                store: "IoError",
                                source: Box::new(e),
                            })?
                    {
                        if tx.send(bs).await.is_err() {
                            break;
                        }
                    }
                    Ok(())
                });
                while let Some(bs) = futures::executor::block_on(rx.recv()) {
                    if let Err(e) = dest.write_all(&bs) {
                        task.abort();
                        return Err(object_store::Error::Generic {
                            store: "IoError",
                            source: Box::new(e),
                        });
                    }
                }
                join(task)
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
        let op = self.inner.clone();
        let from = from.to_string();
        let to = to.to_string();
        block_on(async move {
            op.copy(&from, &to)
                .await
                .map_err(|err| format_object_store_error(err, &from))?;
            Ok(())
        })
    }
}
