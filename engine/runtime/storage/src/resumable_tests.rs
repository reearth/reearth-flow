use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use opendal::{Operator, services};
use reearth_flow_common::uri::Uri;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tracing::instrument::WithSubscriber;

use crate::storage::Storage;

const SESSION_MARKER: &str = "synthetic-session-marker";

#[derive(Clone, Default)]
struct CapturedEvents(Arc<Mutex<String>>);

impl tracing::field::Visit for CapturedEvents {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        write!(self.0.lock().unwrap(), "{}={value:?} ", field.name()).unwrap();
    }
}

impl tracing::Subscriber for CapturedEvents {
    fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _span: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        values.record(&mut self.clone());
    }

    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        event.record(&mut self.clone());
    }

    fn enter(&self, _span: &tracing::span::Id) {}

    fn exit(&self, _span: &tracing::span::Id) {}
}

#[derive(Clone, Copy, Default)]
enum Failure {
    #[default]
    None,
    InterruptedChunk,
    LostFinalResponse,
    ExistingObject,
    ExistingObjectAtCompletion,
    ExistingObjectUntilDeleted,
    UndeletableExistingObject,
    Upload,
    UploadAndAbort,
    InvalidSession,
    Initiation,
}

struct Request {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[derive(Default)]
struct State {
    uploaded: Vec<u8>,
    ranges: Vec<String>,
    initiations: usize,
    status_queries: usize,
    aborts: usize,
    object_deletes: usize,
    completed: bool,
    failed_once: bool,
}

struct GcsMock {
    endpoint: String,
    state: Arc<Mutex<State>>,
    task: JoinHandle<()>,
}

impl Drop for GcsMock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl GcsMock {
    async fn start(failure: Failure) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let session = format!("{endpoint}/session?upload_id={SESSION_MARKER}");
        let state = Arc::new(Mutex::new(State::default()));
        let server_state = state.clone();
        let task = tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let request = read_request(&mut stream).await;
                assert!(!request.headers.contains_key("authorization"));
                let response = respond(
                    &request,
                    &session,
                    failure,
                    &mut server_state.lock().unwrap(),
                );
                if let Some(response) = response {
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
            }
        });
        Self {
            endpoint,
            state,
            task,
        }
    }

    fn storage(&self) -> Storage {
        reearth_flow_common::tls::install_crypto_provider();
        opendal_http_transport_reqwest::install_default();
        let operator = crate::operator::build_operator(
            services::Gcs::default()
                .bucket("test-bucket")
                .endpoint(&self.endpoint)
                .disable_config_load()
                .disable_vm_metadata()
                .skip_signature(),
            true,
        )
        .unwrap();
        Storage::new(Uri::for_test("gs://test-bucket"), operator)
    }
}

async fn read_request(stream: &mut TcpStream) -> Request {
    let mut buffer = Vec::new();
    let header_end = loop {
        let mut chunk = [0; 8192];
        let count = stream.read(&mut chunk).await.unwrap();
        assert_ne!(count, 0, "request ended before headers");
        buffer.extend_from_slice(&chunk[..count]);
        if let Some(index) = buffer.windows(4).position(|value| value == b"\r\n\r\n") {
            break index + 4;
        }
    };
    let text = std::str::from_utf8(&buffer[..header_end]).unwrap();
    let mut lines = text.lines();
    let mut first = lines.next().unwrap().split_whitespace();
    let method = first.next().unwrap().to_string();
    let target = first.next().unwrap().to_string();
    let headers: HashMap<_, _> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    let length = headers
        .get("content-length")
        .map_or(0, |value| value.parse::<usize>().unwrap());
    let mut body = buffer[header_end..].to_vec();
    body.resize(length, 0);
    let already_read = buffer.len() - header_end;
    stream.read_exact(&mut body[already_read..]).await.unwrap();
    Request {
        method,
        target,
        headers,
        body,
    }
}

fn response(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} Mock\r\nConnection: close\r\nContent-Length: {}\r\nContent-Type: application/json\r\n{headers}\r\n{body}",
        body.len()
    )
}

fn completed(size: usize) -> String {
    response(200, "", &format!(r#"{{"size":"{size}","generation":"1"}}"#))
}

fn respond(
    request: &Request,
    session: &str,
    failure: Failure,
    state: &mut State,
) -> Option<String> {
    if request.method == "DELETE" && request.target == "/storage/v1/b/test-bucket/o/artifact.bin" {
        return Some(if matches!(failure, Failure::UndeletableExistingObject) {
            response(
                403,
                "",
                r#"{"error":{"code":403,"message":"delete denied"}}"#,
            )
        } else {
            state.object_deletes += 1;
            response(204, "", "")
        });
    }
    if request.method == "POST" && request.target.contains("uploadType=resumable") {
        assert!(
            request
                .target
                .starts_with("/upload/storage/v1/b/test-bucket/o?")
        );
        assert!(request.target.contains("ifGenerationMatch=0"));
        state.initiations += 1;
        return Some(if matches!(failure, Failure::Initiation) {
            response(
                403,
                &format!("Location: {session}\r\n"),
                &format!(r#"{{"error":{{"code":403,"message":"{SESSION_MARKER}"}}}}"#),
            )
        } else if matches!(failure, Failure::InvalidSession) {
            response(200, &format!("Location: http://[{SESSION_MARKER}\r\n"), "")
        } else if matches!(failure, Failure::ExistingObject)
            || matches!(
                failure,
                Failure::ExistingObjectUntilDeleted | Failure::UndeletableExistingObject
            ) && state.object_deletes == 0
        {
            response(
                412,
                "",
                r#"{"error":{"code":412,"message":"existing object"}}"#,
            )
        } else {
            response(200, &format!("Location: {session}\r\n"), "")
        });
    }
    if request.target != format!("/session?upload_id={SESSION_MARKER}") {
        return Some(response(
            403,
            "",
            r#"{"error":{"code":403,"message":"non-resumable uploads denied"}}"#,
        ));
    }
    if request.method == "DELETE" {
        state.aborts += 1;
        return Some(if matches!(failure, Failure::UploadAndAbort) {
            response(
                400,
                "",
                r#"{"error":{"code":400,"message":"abort rejected"}}"#,
            )
        } else {
            response(204, "", "")
        });
    }
    assert_eq!(request.method, "PUT");
    let range = request.headers.get("content-range").unwrap();
    state.ranges.push(range.clone());
    if matches!(failure, Failure::Upload | Failure::UploadAndAbort) {
        return Some(response(
            403,
            "",
            r#"{"error":{"code":403,"message":"upload rejected"}}"#,
        ));
    }
    if range.starts_with("bytes */") {
        if range == "bytes */0" && !state.completed {
            state.completed = true;
            return Some(completed(0));
        }
        state.status_queries += 1;
        assert!(state.completed);
        return Some(completed(state.uploaded.len()));
    }
    let (positions, total) = range
        .strip_prefix("bytes ")
        .unwrap()
        .split_once('/')
        .unwrap();
    let (start, end) = positions.split_once('-').unwrap();
    let start: usize = start.parse().unwrap();
    let end: usize = end.parse().unwrap();
    assert_eq!(end + 1 - start, request.body.len());
    assert!(
        request.body.len() <= 8 * 1024 * 1024,
        "upload request is not bounded"
    );
    let persisted = state.uploaded.len() - start;
    assert_eq!(&state.uploaded[start..], &request.body[..persisted]);
    let remaining = &request.body[persisted..];
    if total == "*" && matches!(failure, Failure::InterruptedChunk) && !state.failed_once {
        state.failed_once = true;
        state
            .uploaded
            .extend_from_slice(&remaining[..remaining.len() / 2]);
        return Some(response(
            503,
            "",
            r#"{"error":{"code":503,"message":"chunk interrupted"}}"#,
        ));
    }
    if total != "*" && matches!(failure, Failure::ExistingObjectAtCompletion) {
        return Some(response(
            412,
            "",
            r#"{"error":{"code":412,"message":"existing object"}}"#,
        ));
    }
    state.uploaded.extend_from_slice(remaining);
    if total == "*" {
        return Some(response(
            308,
            &format!("Range: bytes=0-{}\r\n", state.uploaded.len() - 1),
            "",
        ));
    }
    assert_eq!(total.parse::<usize>().unwrap(), state.uploaded.len());
    state.completed = true;
    if matches!(failure, Failure::LostFinalResponse) && !state.failed_once {
        state.failed_once = true;
        return None;
    }
    Some(completed(state.uploaded.len()))
}

#[tokio::test]
async fn gcs_artifact_upload_uses_resumable_chunks() {
    let mock = GcsMock::start(Failure::None).await;
    let bytes = Bytes::from(
        (0..(20 * 1024 * 1024 + 123))
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>(),
    );
    mock.storage()
        .put_if_not_exists(Path::new("artifact.bin"), bytes.clone())
        .await
        .unwrap();
    let state = mock.state.lock().unwrap();
    assert_eq!(state.uploaded, bytes);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.ranges.len(), 3);
    assert!(state.completed);
    assert_eq!(state.aborts, 0);
}

#[tokio::test]
async fn gcs_artifact_upload_accepts_small_and_empty_objects() {
    for bytes in [Bytes::new(), Bytes::from_static(b"artifact")] {
        let mock = GcsMock::start(Failure::None).await;
        mock.storage()
            .put_if_not_exists(Path::new("artifact.bin"), bytes.clone())
            .await
            .unwrap();
        let state = mock.state.lock().unwrap();
        assert_eq!(state.uploaded, bytes);
        assert_eq!(state.initiations, 1);
        assert_eq!(state.ranges.len(), 1);
        assert!(state.completed);
    }
}

#[tokio::test]
async fn gcs_artifact_upload_retries_an_interrupted_chunk() {
    let mock = GcsMock::start(Failure::InterruptedChunk).await;
    let bytes = Bytes::from(vec![7; 12 * 1024 * 1024 + 3]);
    mock.storage()
        .put_if_not_exists(Path::new("artifact.bin"), bytes.clone())
        .await
        .unwrap();
    let state = mock.state.lock().unwrap();
    assert_eq!(state.uploaded, bytes);
    assert_eq!(state.ranges.len(), 3);
    assert_eq!(state.ranges[0], state.ranges[1]);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.aborts, 0);
}

#[tokio::test]
async fn gcs_artifact_upload_recovers_a_lost_final_response() {
    let mock = GcsMock::start(Failure::LostFinalResponse).await;
    let bytes = Bytes::from_static(b"artifact");
    mock.storage()
        .put_if_not_exists(Path::new("artifact.bin"), bytes.clone())
        .await
        .unwrap();
    let state = mock.state.lock().unwrap();
    assert_eq!(state.uploaded, bytes);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.status_queries, 1);
    assert_eq!(state.aborts, 0);
}

#[tokio::test]
async fn gcs_artifact_upload_rejects_an_existing_object() {
    let mock = GcsMock::start(Failure::ExistingObject).await;
    let error = mock
        .storage()
        .put_if_not_exists(Path::new("artifact.bin"), Bytes::from_static(b"artifact"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        object_store::Error::Generic {
            store: "ConditionNotMatch",
            ..
        }
    ));
    let state = mock.state.lock().unwrap();
    assert!(state.uploaded.is_empty());
    assert!(!state.completed);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.aborts, 0);
}

#[tokio::test]
async fn gcs_artifact_upload_replaces_an_existing_object() {
    let mock = GcsMock::start(Failure::ExistingObjectUntilDeleted).await;
    let bytes = Bytes::from_static(b"artifact");
    mock.storage()
        .put_resumable(Path::new("artifact.bin"), bytes.clone())
        .await
        .unwrap();
    let state = mock.state.lock().unwrap();
    assert_eq!(state.uploaded, bytes);
    assert!(state.completed);
    assert_eq!(state.initiations, 2);
    assert_eq!(state.object_deletes, 1);
}

#[tokio::test]
async fn gcs_artifact_upload_surfaces_a_failed_replacement_delete() {
    let mock = GcsMock::start(Failure::UndeletableExistingObject).await;
    let error = mock
        .storage()
        .put_resumable(Path::new("artifact.bin"), Bytes::from_static(b"artifact"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        object_store::Error::Generic {
            store: "PermissionDenied",
            ..
        }
    ));
    let state = mock.state.lock().unwrap();
    assert!(!state.completed);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.object_deletes, 0);
}

#[tokio::test]
async fn gcs_artifact_upload_rejects_an_object_created_before_completion() {
    let mock = GcsMock::start(Failure::ExistingObjectAtCompletion).await;
    let bytes = Bytes::from(vec![7; 12 * 1024 * 1024 + 3]);
    let error = mock
        .storage()
        .put_if_not_exists(Path::new("artifact.bin"), bytes)
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        object_store::Error::Generic {
            store: "ConditionNotMatch",
            ..
        }
    ));
    let state = mock.state.lock().unwrap();
    assert!(!state.completed);
    assert_eq!(state.initiations, 1);
    assert_eq!(state.ranges.len(), 2);
    assert_eq!(state.aborts, 1);
}

#[tokio::test]
async fn gcs_artifact_upload_aborts_without_masking_the_upload_failure() {
    for failure in [Failure::Upload, Failure::UploadAndAbort] {
        let mock = GcsMock::start(failure).await;
        let error = mock
            .storage()
            .put_if_not_exists(Path::new("artifact.bin"), Bytes::from_static(b"artifact"))
            .await
            .unwrap_err();
        assert!(matches!(
            &error,
            object_store::Error::Generic {
                store: "PermissionDenied",
                ..
            }
        ));
        assert!(error.to_string().contains("Artifact upload failed"));
        let state = mock.state.lock().unwrap();
        assert!(!state.completed);
        assert_eq!(state.aborts, 1);
    }
}

#[tokio::test]
async fn gcs_artifact_upload_errors_and_logs_hide_session_credentials() {
    for failure in [
        Failure::UploadAndAbort,
        Failure::InvalidSession,
        Failure::Initiation,
    ] {
        let mock = GcsMock::start(failure).await;
        let events = CapturedEvents::default();
        let error = mock
            .storage()
            .put_if_not_exists(Path::new("artifact.bin"), Bytes::from_static(b"artifact"))
            .with_subscriber(events.clone())
            .await
            .unwrap_err();
        assert!(!format!("{error}").contains(SESSION_MARKER));
        assert!(!format!("{error:?}").contains(SESSION_MARKER));
        let object_store::Error::Generic { source, .. } = &error else {
            panic!("unexpected error kind: {error:?}");
        };
        let upload_error = source.downcast_ref::<opendal::Error>().unwrap();
        assert!(std::error::Error::source(upload_error).is_none());
        let recorded = events.0.lock().unwrap();
        assert!(recorded.contains("Storage operation failed"));
        assert!(!recorded.contains(SESSION_MARKER));
    }
}

#[tokio::test]
async fn gcs_artifact_upload_retry_logs_hide_session_credentials() {
    for failure in [Failure::InterruptedChunk, Failure::LostFinalResponse] {
        let mock = GcsMock::start(failure).await;
        let events = CapturedEvents::default();
        mock.storage()
            .put_if_not_exists(
                Path::new("artifact.bin"),
                Bytes::from(vec![7; 12 * 1024 * 1024 + 3]),
            )
            .with_subscriber(events.clone())
            .await
            .unwrap();
        let recorded = events.0.lock().unwrap();
        assert!(recorded.contains("Retrying storage operation"));
        assert!(!recorded.contains(SESSION_MARKER));
    }
}

#[tokio::test]
async fn ordinary_put_still_replaces_objects() {
    let directory = tempfile::tempdir().unwrap();
    let operators = [
        Operator::new(services::Memory::default()).unwrap(),
        Operator::new(services::Fs::default().root(directory.path().to_str().unwrap())).unwrap(),
    ];
    for operator in operators {
        let storage = Storage::new(Uri::for_test("ram://"), operator);
        let path = Path::new("artifact.bin");
        storage.put(path, Bytes::from_static(b"old")).await.unwrap();
        storage.put(path, Bytes::from_static(b"new")).await.unwrap();
        assert_eq!(
            storage.get(path).await.unwrap().bytes().await.unwrap(),
            Bytes::from_static(b"new")
        );
    }
}
