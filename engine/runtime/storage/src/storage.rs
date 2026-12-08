use std::fs;
use std::ops::Range;
use std::path::Path;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;
use std::time::SystemTime;

use bytes::Bytes;
use chrono::DateTime;
use chrono::Utc;
use futures::Stream;
use futures::StreamExt;
use futures::TryStreamExt;
use futures::stream::BoxStream;
use object_store::GetResult;
use object_store::GetResultPayload;
use object_store::ObjectMeta;
use object_store::Result;
use opendal::Buffer;
use opendal::Metadata;
use opendal::Operator;

use reearth_flow_common::uri::Protocol;
use reearth_flow_common::uri::Uri;

const WRITE_CHUNK_SIZE: usize = 8 * 1024 * 1024;

#[derive(Debug)]
pub struct Storage {
    pub(crate) base_uri: Uri,
    pub(crate) inner: Operator,
}

impl std::fmt::Display for Storage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OpenDAL({:?})", self.inner)
    }
}

impl Storage {
    pub fn new(base_uri: Uri, op: Operator) -> Self {
        Self {
            base_uri,
            inner: op,
        }
    }

    /// Sends the object in one request, which must finish within the IO timeout.
    /// Large GCS objects go through `put_if_not_exists`, which uploads resumable chunks.
    pub async fn put(&self, location: &Path, bytes: Bytes) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let _ = self
            .inner
            .write(p, bytes)
            .await
            .map_err(|err| format_object_store_error(err, p))?;
        Ok(())
    }

    /// Creates an object without replacing an existing one.
    /// GCS uses resumable uploads for this conditional write.
    pub async fn put_if_not_exists(&self, location: &Path, bytes: Bytes) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let map_upload_error = |err: opendal::Error| {
            let error = opendal::Error::new(err.kind(), "Artifact upload failed")
                .with_temporary(err.is_temporary());
            match error.kind() {
                opendal::ErrorKind::ConditionNotMatch => object_store::Error::AlreadyExists {
                    path: p.to_string(),
                    source: Box::new(error),
                },
                _ => format_object_store_error(error, p),
            }
        };
        let mut writer = self
            .inner
            .writer_with(p)
            .if_not_exists(true)
            .chunk(WRITE_CHUNK_SIZE)
            .await
            .map_err(map_upload_error)?;
        let result = async {
            writer.write(bytes).await?;
            writer.close().await
        }
        .await;
        if let Err(err) = result {
            if writer.abort().await.is_err() {
                tracing::warn!("Failed to abort incomplete artifact upload");
            }
            return Err(map_upload_error(err));
        }
        Ok(())
    }

    pub async fn create_dir(&self, location: &Path) -> Result<()> {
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
        self.inner
            .create_dir(p.as_str())
            .await
            .map_err(|err| format_object_store_error(err, p.as_str()))
    }

    pub async fn append(&self, location: &Path, bytes: Bytes) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let mut w = self
            .inner
            .writer_with(p)
            .append(true)
            .await
            .map_err(|err| format_object_store_error(err, p))?;
        w.write(bytes)
            .await
            .map_err(|err| format_object_store_error(err, p))?;
        w.close()
            .await
            .map_err(|err| format_object_store_error(err, p))?;
        Ok(())
    }

    pub async fn get(&self, location: &Path) -> Result<GetResult> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let location = object_store::path::Path::parse(p)?;
        let (meta, r) = match self.base_uri.protocol() {
            // HTTP servers may omit Content-Length, so the size comes from the body instead of a HEAD.
            Protocol::Http | Protocol::Https => {
                let r = self
                    .inner
                    .read(p)
                    .await
                    .map_err(|err| format_object_store_error(err, p))?;
                let meta = ObjectMeta {
                    location,
                    last_modified: DateTime::default(),
                    size: r.len() as u64,
                    e_tag: None,
                    version: None,
                };
                (meta, r)
            }
            Protocol::File | Protocol::Ram | Protocol::Google => {
                let meta = self
                    .inner
                    .stat(p)
                    .await
                    .map_err(|err| format_object_store_error(err, p))?;
                let meta = ObjectMeta {
                    location,
                    last_modified: last_modified(&meta),
                    size: meta.content_length(),
                    e_tag: meta.etag().map(|x| x.to_string()),
                    version: None,
                };
                let r = self
                    .inner
                    .read(p)
                    .await
                    .map_err(|err| format_object_store_error(err, p))?;
                (meta, r)
            }
        };
        Ok(GetResult {
            payload: GetResultPayload::Stream(Box::pin(OpendalReader { inner: r })),
            range: (0..meta.size),
            meta,
            attributes: Default::default(),
            extensions: Default::default(),
        })
    }

    pub async fn exists(&self, location: &Path) -> Result<bool> {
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

    pub async fn get_range(&self, location: &Path, range: Range<usize>) -> Result<Bytes> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let bs = self
            .inner
            .read_with(p)
            .range(range.start as u64..range.end as u64)
            .await
            .map_err(|err| format_object_store_error(err, p))?;

        Ok(bs.to_bytes())
    }

    pub async fn head(&self, location: &Path) -> Result<ObjectMeta> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        let meta = self
            .inner
            .stat(p)
            .await
            .map_err(|err| format_object_store_error(err, p))?;

        Ok(ObjectMeta {
            location: object_store::path::Path::parse(p)?,
            last_modified: last_modified(&meta),
            size: meta.content_length(),
            e_tag: None,
            version: None,
        })
    }

    pub async fn delete(&self, location: &Path) -> Result<()> {
        let p = location.to_str().ok_or(object_store::Error::InvalidPath {
            source: object_store::path::Error::InvalidPath {
                path: format!("{location:?}").into(),
            },
        })?;
        self.inner
            .delete(p)
            .await
            .map_err(|err| format_object_store_error(err, p))?;

        Ok(())
    }

    pub async fn list(
        &self,
        prefix: Option<&Path>,
        recursive: bool,
    ) -> Result<BoxStream<'_, Result<Uri>>> {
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
        let stream = self
            .inner
            .lister_with(&path)
            .recursive(recursive)
            .await
            .map_err(|err| format_object_store_error(err, &path))?;

        let stream = stream.then(|res| async {
            let entry = res.map_err(|err| format_object_store_error(err, ""))?;
            Ok(Uri::for_test(&format!(
                "{}/{}",
                self.base_uri.protocol().as_str_with_separator(),
                entry.path()
            )))
        });
        Ok(stream.boxed())
    }

    pub async fn list_with_result(
        &self,
        prefix: Option<&Path>,
        recursive: bool,
    ) -> Result<Vec<Uri>> {
        let result = self.list(prefix, recursive).await?;
        let result = result.collect::<Vec<_>>().await;
        Ok(result
            .iter()
            .filter_map(|x| x.as_ref().ok())
            .cloned()
            .collect::<Vec<_>>())
    }

    pub async fn copy(&self, from: &Path, to: &Path) -> Result<()> {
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
        self.inner
            .copy(from.as_ref(), to.as_ref())
            .await
            .map_err(|err| format_object_store_error(err, from))?;
        Ok(())
    }
}

/// The object's last-modified time, or the Unix epoch if the backend has none.
pub(crate) fn last_modified(meta: &Metadata) -> DateTime<Utc> {
    meta.last_modified()
        .map(|t| DateTime::<Utc>::from(SystemTime::from(t)))
        .unwrap_or_default()
}

pub(crate) fn format_object_store_error(err: opendal::Error, path: &str) -> object_store::Error {
    use opendal::ErrorKind;
    match err.kind() {
        ErrorKind::NotFound => object_store::Error::NotFound {
            path: path.to_string(),
            source: Box::new(err),
        },
        ErrorKind::Unsupported => object_store::Error::NotSupported {
            source: Box::new(err),
        },
        ErrorKind::AlreadyExists => object_store::Error::AlreadyExists {
            path: path.to_string(),
            source: Box::new(err),
        },
        kind => object_store::Error::Generic {
            store: kind.into_static(),
            source: Box::new(err),
        },
    }
}

struct OpendalReader {
    inner: Buffer,
}

impl Stream for OpendalReader {
    type Item = Result<Bytes>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner
            .try_poll_next_unpin(cx)
            .map(|x| x)
            .map_err(|e| object_store::Error::Generic {
                store: "IoError",
                source: Box::new(e),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendal::services;
    use reearth_flow_common::uri::Uri;
    use std::path::Path;

    async fn create_test_object_store() -> Storage {
        let op = Operator::new(services::Memory::default()).unwrap();
        let object_store = Storage::new(Uri::for_test("ram://"), op);

        let path = Path::new("/data/test.txt");
        let bytes = Bytes::from_static(b"hello, world!");
        object_store.put(path, bytes).await.unwrap();

        let path = Path::new("/data/nested/test.txt");
        let bytes = Bytes::from_static(b"hello, world! I am nested.");
        object_store.put(path, bytes).await.unwrap();
        object_store
    }

    /// OpenDAL installs no HTTP transport with the features the engine uses;
    /// without one, GCS and HTTP requests fail before reaching the network.
    #[tokio::test]
    async fn test_http_transport_is_installed() {
        let resolver = crate::resolve::StorageResolver::new();
        // Port 9 (discard) is closed on a normal host: the request fails to connect.
        let storage = resolver
            .resolve(&Uri::for_test("http://127.0.0.1:9/"))
            .unwrap();

        let err = storage.head(Path::new("/missing")).await.unwrap_err();

        assert!(
            !format!("{err:?}").contains("not installed"),
            "unexpected error: {err:?}"
        );
    }

    async fn serve_http_object(
        body: &'static str,
        content_length: bool,
    ) -> (String, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    let count = stream.read(&mut chunk).await.unwrap();
                    assert_ne!(count, 0, "request ended before headers");
                    request.extend_from_slice(&chunk[..count]);
                }
                let head = request.starts_with(b"HEAD ");
                let response = match (head, content_length) {
                    (true, true) => format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    ),
                    (true, false) => "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_string(),
                    (false, true) => format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    ),
                    (false, false) => format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                        body.len()
                    ),
                };
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (endpoint, task)
    }

    #[tokio::test]
    async fn test_http_get_reads_objects_with_and_without_content_length() {
        for content_length in [true, false] {
            let (endpoint, server) = serve_http_object("workflow body", content_length).await;
            let storage = crate::resolve::StorageResolver::new()
                .resolve(&Uri::for_test(&endpoint))
                .unwrap();

            let result = storage.get(Path::new("/workflow.yml")).await;

            server.abort();
            let result = result.unwrap_or_else(|err| {
                panic!("get failed with content_length={content_length}: {err:?}")
            });
            assert_eq!(result.meta.size, 13);
            assert_eq!(
                result.bytes().await.unwrap(),
                Bytes::from_static(b"workflow body")
            );
        }
    }

    #[tokio::test]
    async fn test_basic() {
        let op = Operator::new(services::Memory::default()).unwrap();
        let object_store = Storage::new(Uri::for_test("ram://"), op);

        // Retrieve a specific file
        let path = Path::new("/data/test.txt");
        let bytes = Bytes::from_static(b"hello, world!");
        object_store.put(path, bytes.clone()).await.unwrap();

        let meta = object_store.head(path).await.unwrap();

        assert_eq!(meta.size, 13);

        assert_eq!(
            object_store.get(path).await.unwrap().bytes().await.unwrap(),
            bytes
        );
    }

    #[tokio::test]
    async fn test_list() {
        let object_store = create_test_object_store().await;
        let path = Path::new("/data/");
        let results = object_store
            .list(Some(path), false)
            .await
            .unwrap()
            .collect::<Vec<_>>()
            .await;
        assert_eq!(results.len(), 2);
        let locations = results
            .iter()
            .map(|x| x.as_ref().unwrap())
            .collect::<Vec<_>>();
        let p1 = Uri::for_test("ram:///data/nested/");
        let p2 = Uri::for_test("ram:///data/test.txt");
        let expected_files = vec![&p1, &p2];
        assert_eq!(locations, expected_files);
    }

    #[tokio::test]
    async fn test_fs_list_nested_directories() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("schemas/nested");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("leaf.txt"), b"fixture").unwrap();
        let resolver = crate::resolve::StorageResolver::new();
        let uri = Uri::for_test(directory.path().to_str().unwrap());
        let storage = resolver.resolve(&uri).unwrap();

        let entries = storage
            .list_with_result(Some(directory.path()), true)
            .await
            .unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.to_string().ends_with("schemas/nested/leaf.txt"))
        );
        let entries = storage.list_sync(Some(directory.path()), true).unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.to_string().ends_with("schemas/nested/leaf.txt"))
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_fs_list_symlinked_directory() {
        let directory = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        std::fs::write(target.path().join("schema.xsd"), b"fixture").unwrap();
        std::os::unix::fs::symlink(target.path(), directory.path().join("schemas")).unwrap();
        let resolver = crate::resolve::StorageResolver::new();
        let uri = Uri::for_test(directory.path().to_str().unwrap());
        let storage = resolver.resolve(&uri).unwrap();

        let entries = storage
            .list_with_result(Some(directory.path()), true)
            .await
            .unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.path() == directory.path().join("schemas"))
        );
        let entries = storage.list_sync(Some(directory.path()), true).unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.path() == directory.path().join("schemas"))
        );
        let entries = storage
            .inner
            .list(&format!("{}/", directory.path().display()))
            .await
            .unwrap();
        assert!(
            entries
                .iter()
                .any(|entry| entry.path().ends_with("schemas/") && entry.metadata().is_dir())
        );
        let schema = storage
            .get(&directory.path().join("schemas/schema.xsd"))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(schema.as_ref(), b"fixture");
    }

    /// OpenDAL's own blocking operator panics when called from async code.
    #[tokio::test]
    async fn test_sync_calls_inside_async_context() {
        let op = Operator::new(services::Memory::default()).unwrap();
        let storage = Storage::new(Uri::for_test("ram://"), op);
        let path = Path::new("/data/sync.txt");

        storage
            .put_sync(path, Bytes::from_static(b"hello"))
            .unwrap();

        assert_eq!(
            storage.get_sync(path).unwrap(),
            Bytes::from_static(b"hello")
        );
        assert_eq!(storage.head_sync(path).unwrap().size, 5);
    }

    #[test]
    fn test_stream_to_file_sync() {
        use std::io::{Read, Seek, SeekFrom};

        let op = Operator::new(services::Memory::default()).unwrap();
        let storage = Storage::new(Uri::for_test("ram://"), op);

        let data = b"hello, world!";
        storage
            .put_sync(Path::new("/data/test.bin"), Bytes::from_static(data))
            .unwrap();

        let mut tmp = tempfile::tempfile().unwrap();
        storage
            .stream_to_file_sync(Path::new("/data/test.bin"), &mut tmp)
            .unwrap();

        tmp.seek(SeekFrom::Start(0)).unwrap();
        let mut buf = Vec::new();
        tmp.read_to_end(&mut buf).unwrap();
        assert_eq!(buf, data);
    }

    #[test]
    fn test_stream_to_file_sync_missing_object() {
        let op = Operator::new(services::Memory::default()).unwrap();
        let storage = Storage::new(Uri::for_test("ram://"), op);
        let mut tmp = tempfile::tempfile().unwrap();

        let err = storage
            .stream_to_file_sync(Path::new("/data/missing.bin"), &mut tmp)
            .unwrap_err();

        assert!(
            err.to_string().contains("NotFound"),
            "unexpected error: {err:?}"
        );
    }
}
