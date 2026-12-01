use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::http::StatusCode;
use reearth_flow_common::uri::Uri;
use reearth_flow_storage::resolve::StorageResolver;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize, Clone)]
pub struct RunRequest {
    /// Validated and logged by the wrapper; not passed to the worker CLI.
    pub job_id: String,
    pub workflow_url: String,
    pub metadata_path: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub previous_job_id: Option<String>,
    #[serde(default)]
    pub start_node_id: Option<String>,
    /// Polled by the wrapper for cancellation; not passed to the worker CLI.
    pub cancel_flag_uri: String,
}

/// Request body for `POST /probe-schema`.
///
/// Probe is read-only and fast: no work-root, no cancel-flag, no metadata.
#[derive(Debug, Deserialize, Clone)]
pub struct ProbeRequest {
    /// Validated for path safety and passed to the worker CLI as `--job-id`
    /// (published in the completion event so the server can finalize the job).
    pub job_id: String,
    pub workflow_url: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub sample_size: Option<usize>,
    /// Destination URI (gs://...) where the worker writes the JSON report.
    pub report_url: String,
}

/// Build the argv (excluding the program name) for the
/// `reearth-flow-worker probe-schema` subcommand.
pub fn build_probe_args(req: &ProbeRequest) -> Vec<String> {
    let mut args = vec![
        "probe-schema".to_string(),
        "--workflow".to_string(),
        req.workflow_url.clone(),
        "--report-url".to_string(),
        req.report_url.clone(),
        "--job-id".to_string(),
        req.job_id.clone(),
    ];
    for (k, v) in &req.variables {
        args.push("--var".to_string());
        args.push(format!("{k}={v}"));
    }
    if let Some(n) = req.sample_size {
        args.push("--sample-size".to_string());
        args.push(n.to_string());
    }
    args
}

/// The `/render-view` request body. Field names are the JSON the API sends; see
/// `renderViewRequest` in `server/api/internal/infrastructure/cloudrunworker/worker.go`.
#[cfg(feature = "new-geometry")]
#[derive(Debug, Clone, serde::Deserialize)]
pub struct RenderViewRequest {
    pub input_uri: String,
    pub output_uri: String,
    pub report_url: String,
    pub name: String,
    pub shape: String,
    #[serde(default)]
    pub row: Option<usize>,
    #[serde(default)]
    pub filter: Option<String>,
    pub draco: bool,
    pub texel_size: f64,
    pub texture_codec: String,
    pub target_tile_size: u64,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub extent: i32,
    pub max_tile_bytes: u64,
    /// Absent from an API that predates it, which leaves the template
    /// root-relative.
    #[serde(default)]
    pub tiles_url: Option<String>,
}

/// The argument vector for `reearth-flow-worker render-view`.
#[cfg(feature = "new-geometry")]
pub fn build_render_view_args(req: &RenderViewRequest) -> Vec<String> {
    let mut args = vec![
        "render-view".to_string(),
        "--input".to_string(),
        req.input_uri.clone(),
        "--output".to_string(),
        req.output_uri.clone(),
        "--report-url".to_string(),
        req.report_url.clone(),
        "--name".to_string(),
        req.name.clone(),
        "--shape".to_string(),
        req.shape.clone(),
        "--texel-size".to_string(),
        req.texel_size.to_string(),
        "--texture-codec".to_string(),
        req.texture_codec.clone(),
        "--target-tile-size".to_string(),
        req.target_tile_size.to_string(),
        "--min-zoom".to_string(),
        req.min_zoom.to_string(),
        "--max-zoom".to_string(),
        req.max_zoom.to_string(),
        "--extent".to_string(),
        req.extent.to_string(),
        "--max-tile-bytes".to_string(),
        req.max_tile_bytes.to_string(),
    ];
    if let Some(row) = req.row {
        args.push("--row".to_string());
        args.push(row.to_string());
    }
    // Joined with `=`: a filter is the user's expression, and as a separate
    // argument one starting with `-` would be read as the next flag.
    if let Some(filter) = &req.filter {
        args.push(format!("--filter={filter}"));
    }
    if let Some(url) = &req.tiles_url {
        args.push(format!("--tiles-url={url}"));
    }
    // Draco is on by default in the subcommand, so only the opt-out is passed.
    if !req.draco {
        args.push("--no-draco".to_string());
    }
    args
}

/// Build the argv (excluding the program name) for the `reearth-flow-worker` CLI.
pub fn build_worker_args(req: &RunRequest) -> Vec<String> {
    let mut args = vec![
        "--workflow".to_string(),
        req.workflow_url.clone(),
        "--metadata-path".to_string(),
        req.metadata_path.clone(),
    ];
    for (k, v) in &req.variables {
        args.push("--var".to_string());
        args.push(format!("{k}={v}"));
    }
    if let Some(prev) = &req.previous_job_id {
        args.push("--previous-job-id".to_string());
        args.push(prev.clone());
    }
    if let Some(node) = &req.start_node_id {
        args.push("--start-node-id".to_string());
        args.push(node.clone());
    }
    args
}

/// Create a unique work root for a request under `base` (e.g. /work).
pub fn make_work_root(base: &Path, job_id: &str) -> std::io::Result<PathBuf> {
    let root = base.join(job_id);
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

/// Returns true if the cancel-flag object exists at `uri`.
/// Uses `head()` (backend-aware) not `exists()` (local-fs only).
pub async fn cancel_requested(resolver: &Arc<StorageResolver>, uri: &Uri) -> bool {
    match resolver.resolve(uri) {
        // head() Err is the normal "no flag yet" case (every poll) — do not log it.
        Ok(storage) => storage.head(uri.path().as_path()).await.is_ok(),
        Err(e) => {
            eprintln!("[wrapper] resolve cancel uri failed: {e}");
            false
        }
    }
}

/// Validate a job_id is safe as a single path segment (prevents rm -rf traversal).
/// Accepts ASCII alphanumeric, `-`, and `_` only (covers UUIDs).
pub fn validate_job_id(job_id: &str) -> Result<(), String> {
    if job_id.is_empty() {
        return Err("job_id must not be empty".to_string());
    }
    if !job_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(
            "job_id must contain only ASCII alphanumeric characters, '-', or '_'".to_string(),
        );
    }
    Ok(())
}

/// Remove the work root; never panics. Logs on failure.
pub fn cleanup_work_root(root: &Path) {
    if root.exists()
        && let Err(e) = std::fs::remove_dir_all(root)
    {
        eprintln!("[wrapper] failed to cleanup {root:?}: {e}");
    }
}

/// A work root for one request, removed when dropped.
///
/// Removal is tied to `Drop` rather than called at each return so it also runs
/// when the request itself is dropped mid-await. A child that is killed never
/// cleans up after itself, and on Cloud Run local disk is memory.
pub struct ScratchRoot(PathBuf);

impl ScratchRoot {
    /// A root under a fresh name, so no other request is ever handed it.
    pub fn new(base: &Path) -> std::io::Result<Self> {
        make_work_root(base, &uuid::Uuid::new_v4().to_string()).map(Self)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchRoot {
    fn drop(&mut self) {
        cleanup_work_root(&self.0);
    }
}

/// How a child run under [`run_bounded`] ended.
#[derive(Debug)]
pub enum Bounded {
    /// The child exited by itself, with everything it wrote to stderr.
    Exited {
        status: std::process::ExitStatus,
        stderr: Vec<u8>,
    },
    /// The child was still running at the limit, and has been killed and reaped.
    TimedOut,
}

/// Run `command` to completion, killing it if it is still running after `limit`.
///
/// stderr is always captured; stdout is left as the caller configured it. The
/// child and every process it started are also killed if the returned future is
/// dropped, so a request that goes away takes them with it instead of leaving
/// them running unobserved.
///
/// `scratch`, when given, is the root the child writes into. It is removed only
/// once the child has exited, however the run ends, so nothing the child is
/// still writing can leave it behind.
pub async fn run_bounded(
    mut command: tokio::process::Command,
    limit: std::time::Duration,
    scratch: Option<ScratchRoot>,
) -> std::io::Result<Bounded> {
    use tokio::io::AsyncReadExt;

    let child = spawn_in_own_group(command.stderr(std::process::Stdio::piped()))?;
    let mut running = Running {
        child: Some(child),
        scratch,
    };
    let child = running.child.as_mut().expect("the child was just spawned");
    let mut stderr = child.stderr.take();
    // stderr is drained alongside the wait: a child blocked on a full pipe
    // would otherwise never exit, and be reported as timed out.
    let finished = tokio::time::timeout(limit, async {
        let mut buf = Vec::new();
        let read = async {
            if let Some(stderr) = stderr.as_mut() {
                let _ = stderr.read_to_end(&mut buf).await;
            }
        };
        let (status, ()) = tokio::join!(child.wait(), read);
        status.map(|status| (status, buf))
    })
    .await;

    let outcome = match finished {
        Ok(result) => {
            let (status, stderr) = result?;
            Bounded::Exited { status, stderr }
        }
        Err(_elapsed) => {
            stop(child).await?;
            Bounded::TimedOut
        }
    };
    running.release();
    Ok(outcome)
}

/// Spawn `command` in a process group of its own, so [`stop`] reaches every
/// process it starts.
fn spawn_in_own_group(
    command: &mut tokio::process::Command,
) -> std::io::Result<tokio::process::Child> {
    #[cfg(unix)]
    command.process_group(0);
    command.kill_on_drop(true).spawn()
}

/// Kill `child` and every process in its group, then wait for `child` to exit.
async fn stop(child: &mut tokio::process::Child) -> std::io::Result<()> {
    kill_group(child);
    child.kill().await
}

/// Send SIGKILL to the process group led by `child`.
///
/// The group's id is the child's pid, which cannot be given to another process
/// until the child is reaped. `id()` is `None` from then on, so a reaped child's
/// id is never signalled and another run's group is never hit.
fn kill_group(child: &tokio::process::Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id().and_then(|pid| libc::pid_t::try_from(pid).ok()) {
        // SAFETY: `kill` takes no pointers and has no memory-safety preconditions.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
}

/// A child and the scratch root it writes into, released in that order.
struct Running {
    child: Option<tokio::process::Child>,
    scratch: Option<ScratchRoot>,
}

impl Running {
    /// The child has exited, so its scratch root can go.
    fn release(&mut self) {
        self.child = None;
        self.scratch = None;
    }
}

impl Drop for Running {
    /// Reached with the child still held only when the run was dropped before
    /// it ended, as a handler is when its request goes away. Waiting for the
    /// child to exit needs a task, so the scratch root goes on that task once
    /// [`stop`] returns. Outside a runtime there is nothing to wait with: the
    /// group is killed and the root removed at once.
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let scratch = self.scratch.take();
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn(async move {
                    let _ = stop(&mut child).await;
                    drop(scratch);
                });
            }
            Err(_) => {
                kill_group(&child);
                drop((child, scratch));
            }
        }
    }
}

/// Serve one `/run` request: run the worker under a work root of its own until
/// it exits or the request's cancel flag appears.
///
/// Dropping the returned future kills the worker and removes its work root once
/// the worker has exited.
///
/// Response: `{"status": "COMPLETED"|"CANCELLED"|"FAILED", "error"?: string}`.
pub async fn serve_run(
    worker_bin: &str,
    work_base: &Path,
    resolver: &Arc<StorageResolver>,
    req: &RunRequest,
) -> (StatusCode, Value) {
    use std::str::FromStr;

    if let Err(e) = validate_job_id(&req.job_id) {
        return (
            StatusCode::BAD_REQUEST,
            json!({"status": "FAILED", "error": e}),
        );
    }
    let cancel_uri = match Uri::from_str(&req.cancel_flag_uri) {
        Ok(u) => u,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                json!({"status": "FAILED", "error": format!("bad cancel_flag_uri: {e}")}),
            );
        }
    };
    let scratch = match ScratchRoot::new(work_base) {
        Ok(s) => s,
        Err(e) => return failed(e.to_string()),
    };

    let child = match spawn_in_own_group(
        tokio::process::Command::new(worker_bin)
            .args(build_worker_args(req))
            .env("FLOW_RUNTIME_WORKING_DIRECTORY", scratch.path())
            .env("TMPDIR", scratch.path())
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit()),
    ) {
        Ok(c) => c,
        Err(e) => return failed(e.to_string()),
    };
    eprintln!(
        "[wrapper] spawned job {} pid={}",
        req.job_id,
        child.id().unwrap_or(0)
    );
    let mut running = Running {
        child: Some(child),
        scratch: Some(scratch),
    };
    let child = running.child.as_mut().expect("the child was just spawned");

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                running.release();
                return if status.success() {
                    (StatusCode::OK, json!({"status": "COMPLETED"}))
                } else {
                    failed(format!("worker exit: {status}"))
                };
            }
            Ok(None) => {}
            Err(e) => return failed(e.to_string()),
        }

        let cancelled = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            cancel_requested(resolver, &cancel_uri),
        )
        .await
        .unwrap_or(false);
        if cancelled {
            eprintln!("[wrapper] cancel flag seen for {} -> killing", req.job_id);
            let _ = stop(child).await;
            running.release();
            return (StatusCode::OK, json!({"status": "CANCELLED"}));
        }

        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

/// The FAILED response for a worker subprocess that exited unsuccessfully.
///
/// The child's stderr is buffered whole, so `MAX_STDERR` bounds the JSON
/// response, not what the child can allocate here. Only the tail is kept, where
/// the actionable error usually is.
///
/// Note stderr is piped rather than inherited, so unlike stdout it does NOT also
/// reach the container log: this tail is the only copy that survives. Bounding
/// the child's own output would mean teeing it.
pub fn worker_failure(status: std::process::ExitStatus, stderr: &[u8]) -> (StatusCode, Value) {
    const MAX_STDERR: usize = 8 * 1024;
    let stderr = String::from_utf8_lossy(stderr);
    let trimmed = stderr.trim();
    let detail = if trimmed.len() > MAX_STDERR {
        // Move the cut point up to the next UTF-8 char boundary so the byte
        // slice never lands mid-character.
        let mut cut = trimmed.len() - MAX_STDERR;
        while cut < trimmed.len() && !trimmed.is_char_boundary(cut) {
            cut += 1;
        }
        format!("...(truncated) {}", &trimmed[cut..])
    } else {
        trimmed.to_string()
    };
    let error = if detail.is_empty() {
        format!("worker exit: {status}")
    } else {
        format!("worker exit: {status} - {detail}")
    };
    failed(error)
}

fn failed(error: impl Into<String>) -> (StatusCode, Value) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        json!({"status": "FAILED", "error": error.into()}),
    )
}

/// How long a render may run before it is killed.
///
/// Kept below the API's own wait (`renderTimeout`, 2 minutes, in
/// `server/api/internal/usecase/interactor/intermediatedataview.go`) so the API
/// hears how a render ended: this limit plus [`FAILED_REPORT_BUDGET`] is the
/// longest a stopped render takes to answer. A render left running after the API stopped
/// waiting would get no CPU anyway: the debug worker Service is allocated CPU
/// only while a request is open, and it takes one request per instance, so a
/// leftover render would also share its instance with whatever Cloud Run sent
/// there next.
#[cfg(feature = "new-geometry")]
pub const RENDER_VIEW_TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(100);

/// How long recording a failed render's report may take before the handler
/// answers without it. Storage calls carry their own timeouts and retries, far
/// longer than this, so without a budget a slow bucket could hold the answer
/// past the API's wait. With it, a stopped render is answered within
/// [`RENDER_VIEW_TIME_LIMIT`] plus this, which stays inside the API's 2 minutes.
#[cfg(feature = "new-geometry")]
pub const FAILED_REPORT_BUDGET: std::time::Duration = std::time::Duration::from_secs(10);

/// Serve one `/render-view` request: run the `render-view` subprocess under
/// `limit` and answer with how it ended.
///
/// Like probe, this needs no cancel flag, and the render reads and writes its
/// input and output through the storage resolver. It does get a scratch root of
/// its own as `TMPDIR`: the render stages its input there, and a render killed at
/// the time limit never removes what it staged.
///
/// A render that drew nothing exits zero with its reason in the report, so it
/// comes back COMPLETED here. Only a fault, or running out of time, is FAILED,
/// and either leaves a failed report saying why when the render left none.
#[cfg(feature = "new-geometry")]
pub async fn serve_render_view(
    worker_bin: &str,
    work_base: &Path,
    resolver: &StorageResolver,
    req: &RenderViewRequest,
    limit: std::time::Duration,
    report_budget: std::time::Duration,
) -> (StatusCode, Value) {
    // Handed to `run_bounded`, which removes it once the child has exited,
    // however the request ends.
    let scratch = match ScratchRoot::new(work_base) {
        Ok(s) => s,
        Err(e) => {
            record_failure(resolver, req, START_FAILED, report_budget).await;
            return failed(e.to_string());
        }
    };

    let mut command = tokio::process::Command::new(worker_bin);
    command
        .args(build_render_view_args(req))
        .env("TMPDIR", scratch.path())
        .stdout(std::process::Stdio::inherit());

    match run_bounded(command, limit, Some(scratch)).await {
        Ok(Bounded::Exited { status, .. }) if status.success() => {
            (StatusCode::OK, json!({"status": "COMPLETED"}))
        }
        Ok(Bounded::Exited { status, stderr }) => {
            // The answer carries the stderr for the log; the report gets a
            // reason the user can act on.
            record_failure(resolver, req, &exit_reason(status), report_budget).await;
            worker_failure(status, &stderr)
        }
        Ok(Bounded::TimedOut) => {
            let error = format!(
                "the render did not finish within {} seconds and was stopped",
                limit.as_secs()
            );
            eprintln!("[wrapper] render-view {}: {error}", req.name);
            record_failure(resolver, req, &error, report_budget).await;
            failed(error)
        }
        Err(e) => {
            record_failure(resolver, req, START_FAILED, report_budget).await;
            failed(e.to_string())
        }
    }
}

/// What the user is told when the render process could not be started.
#[cfg(feature = "new-geometry")]
const START_FAILED: &str = "the renderer could not be started";

/// What the user is told about a render that exited unsuccessfully without
/// writing a report of its own.
#[cfg(feature = "new-geometry")]
fn exit_reason(status: std::process::ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        // Nothing in the worker sends SIGKILL to a render that is still within
        // its limit, so the kernel's out-of-memory killer is the likely sender.
        if status.signal() == Some(libc::SIGKILL) {
            return "the render was killed, most likely because it ran out of memory".to_string();
        }
        // A panic aborts in release builds and exits 101 in debug ones.
        let crashed = matches!(
            status.signal(),
            Some(libc::SIGABRT | libc::SIGSEGV | libc::SIGBUS | libc::SIGILL | libc::SIGFPE)
        );
        if crashed || status.code() == Some(101) {
            return "the renderer crashed".to_string();
        }
        if status.signal().is_some() {
            return "the render was stopped".to_string();
        }
    }
    "the render failed before it could record why".to_string()
}

/// Record a failed render's report within `budget`, logging instead of failing
/// when it cannot. The answer to the request carries the reason anyway, so a
/// report that cannot be written in time is given up rather than waited for.
#[cfg(feature = "new-geometry")]
async fn record_failure(
    resolver: &StorageResolver,
    req: &RenderViewRequest,
    error: &str,
    budget: std::time::Duration,
) {
    match tokio::time::timeout(budget, record_failed_render(resolver, req, error)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => eprintln!("[wrapper] render-view {}: {e}", req.name),
        Err(_) => eprintln!(
            "[wrapper] render-view {}: gave up writing its report after {budget:?}",
            req.name
        ),
    }
}

/// Whether `head` found no report, so one should be written. Only a confirmed
/// absence counts: any other error might hide the render's own report, which
/// is left alone.
#[cfg(feature = "new-geometry")]
fn report_missing(head: object_store::Result<object_store::ObjectMeta>) -> Result<bool, String> {
    match head {
        Ok(_) => Ok(false),
        Err(object_store::Error::NotFound { .. }) => Ok(true),
        Err(e) => Err(format!(
            "cannot tell whether the render left a report, so none was written: {e}"
        )),
    }
}

/// Write the report for a render that failed without one, so the reason
/// reaches the user as the view's outcome rather than as a failed call.
///
/// A report already in place is kept: the API removes the previous report
/// before it asks for a render, so one found here was written by this render,
/// and the render's own account is the better one.
#[cfg(feature = "new-geometry")]
async fn record_failed_render(
    resolver: &StorageResolver,
    req: &RenderViewRequest,
    error: &str,
) -> Result<(), String> {
    use crate::render_view::report::{Report, Shape};
    use std::str::FromStr;

    let shape = Shape::parse(&req.shape)
        .ok_or_else(|| format!("no report for unknown shape {:?}", req.shape))?;
    let uri = Uri::from_str(&req.report_url).map_err(|e| format!("bad report_url: {e}"))?;
    let storage = resolver
        .resolve(&uri)
        .map_err(|e| format!("cannot resolve report_url: {e}"))?;
    let path = uri.path();
    if !report_missing(storage.head(path.as_path()).await)? {
        return Ok(());
    }

    let report = Report::failed(shape, req.row, req.filter.clone(), error.to_string());
    let body = serde_json::to_vec(&report.to_json())
        .map_err(|e| format!("cannot serialise the report: {e}"))?;
    storage
        .put(path.as_path(), bytes::Bytes::from(body))
        .await
        .map_err(|e| format!("cannot write the report to {}: {e}", req.report_url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn maps_required_args() {
        let req = RunRequest {
            job_id: "j1".into(),
            workflow_url: "https://wf".into(),
            metadata_path: "gs://md".into(),
            variables: Default::default(),
            previous_job_id: None,
            start_node_id: None,
            cancel_flag_uri: "gs://b/cancel/j1".into(),
        };
        assert_eq!(
            build_worker_args(&req),
            vec!["--workflow", "https://wf", "--metadata-path", "gs://md"]
        );
    }

    #[test]
    fn maps_optional_args() {
        let req = RunRequest {
            job_id: "j1".into(),
            workflow_url: "https://wf".into(),
            metadata_path: "gs://md".into(),
            variables: HashMap::from([("A".into(), "1".into())]),
            previous_job_id: Some("prev".into()),
            start_node_id: Some("node".into()),
            cancel_flag_uri: "gs://b/cancel/j1".into(),
        };
        let args = build_worker_args(&req);
        assert!(args.windows(2).any(|w| w == ["--var", "A=1"]));
        assert!(args.windows(2).any(|w| w == ["--previous-job-id", "prev"]));
        assert!(args.windows(2).any(|w| w == ["--start-node-id", "node"]));
    }

    #[test]
    fn maps_multiple_variables() {
        let req = RunRequest {
            job_id: "j1".into(),
            workflow_url: "https://wf".into(),
            metadata_path: "gs://md".into(),
            variables: HashMap::from([("A".into(), "1".into()), ("B".into(), "2".into())]),
            previous_job_id: None,
            start_node_id: None,
            cancel_flag_uri: "gs://b/cancel/j1".into(),
        };
        let args = build_worker_args(&req);
        assert!(args.windows(2).any(|w| w == ["--var", "A=1"]));
        assert!(args.windows(2).any(|w| w == ["--var", "B=2"]));
        assert_eq!(args.iter().filter(|a| *a == "--var").count(), 2);
    }

    #[test]
    fn probe_args_required_only() {
        let req = ProbeRequest {
            job_id: "j1".into(),
            workflow_url: "gs://b/wf.yml".into(),
            variables: Default::default(),
            sample_size: None,
            report_url: "gs://b/reports/j1.json".into(),
        };
        assert_eq!(
            build_probe_args(&req),
            vec![
                "probe-schema",
                "--workflow",
                "gs://b/wf.yml",
                "--report-url",
                "gs://b/reports/j1.json",
                "--job-id",
                "j1",
            ]
        );
    }

    #[test]
    fn probe_args_with_sample_size_and_vars() {
        let req = ProbeRequest {
            job_id: "j1".into(),
            workflow_url: "gs://b/wf.yml".into(),
            variables: HashMap::from([("A".into(), "1".into()), ("B".into(), "2".into())]),
            sample_size: Some(25),
            report_url: "gs://b/reports/j1.json".into(),
        };
        let args = build_probe_args(&req);
        // Subcommand first, required flags present including --report-url.
        assert_eq!(args.first().map(String::as_str), Some("probe-schema"));
        assert!(
            args.windows(2)
                .any(|w| w == ["--workflow", "gs://b/wf.yml"])
        );
        assert!(
            args.windows(2)
                .any(|w| w == ["--report-url", "gs://b/reports/j1.json"])
        );
        // Optional --sample-size mapped.
        assert!(args.windows(2).any(|w| w == ["--sample-size", "25"]));
        // Each variable becomes a repeated --var k=v pair.
        assert!(args.windows(2).any(|w| w == ["--var", "A=1"]));
        assert!(args.windows(2).any(|w| w == ["--var", "B=2"]));
        assert_eq!(args.iter().filter(|a| *a == "--var").count(), 2);
    }

    #[test]
    fn probe_args_omits_sample_size_when_absent() {
        let req = ProbeRequest {
            job_id: "j1".into(),
            workflow_url: "gs://b/wf.yml".into(),
            variables: Default::default(),
            sample_size: None,
            report_url: "gs://b/reports/j1.json".into(),
        };
        let args = build_probe_args(&req);
        assert!(!args.iter().any(|a| a == "--sample-size"));
    }

    #[test]
    fn work_root_create_and_cleanup() {
        let base = std::env::temp_dir().join(format!("wrap-test-{}", uuid::Uuid::new_v4()));
        let root = make_work_root(&base, "job-123").unwrap();
        std::fs::write(root.join("blob"), b"x").unwrap();
        assert!(root.exists());
        cleanup_work_root(&root);
        assert!(!root.exists());
        cleanup_work_root(&base); // tidy parent
    }

    #[test]
    fn validate_job_id_accepts_uuid() {
        assert!(validate_job_id("6b34bf72-1993-450d-b447-60a586a792dc").is_ok());
    }

    #[test]
    fn validate_job_id_rejects_empty_and_traversal() {
        assert!(validate_job_id("").is_err());
        assert!(validate_job_id("../etc").is_err());
        assert!(validate_job_id("a/b").is_err());
        assert!(validate_job_id("a\\b").is_err());
        assert!(validate_job_id(".").is_err());
        assert!(validate_job_id("..").is_err());
    }

    #[tokio::test]
    async fn cancel_flag_detected_via_file_uri() {
        let dir = std::env::temp_dir().join(format!("cancel-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let flag = dir.join("flag");
        // Construct a file:// URI from the absolute path.
        let uri_str = format!("file://{}", flag.display());
        let uri = Uri::for_test(&uri_str);
        let resolver = Arc::new(StorageResolver::new());

        // Flag does not exist yet — cancel_requested must return false.
        assert!(!cancel_requested(&resolver, &uri).await);

        // Write the flag file — cancel_requested must now return true.
        std::fs::write(&flag, b"cancel").unwrap();
        assert!(cancel_requested(&resolver, &uri).await);

        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(all(test, unix))]
mod bounded_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// A shell that records its pid and then becomes `sleep`, so the pid it
    /// records is the process `run_bounded` has to stop.
    fn sleeper(pid_file: &Path, seconds: u32) -> tokio::process::Command {
        let mut command = tokio::process::Command::new("sh");
        command.arg("-c").arg(format!(
            "echo $$ > '{}'; exec sleep {seconds}",
            pid_file.display()
        ));
        command
    }

    async fn read_pid(pid_file: &Path) -> String {
        for _ in 0..100 {
            if let Ok(pid) = std::fs::read_to_string(pid_file)
                && !pid.trim().is_empty()
            {
                return pid.trim().to_string();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the child never wrote its pid");
    }

    /// Alive and not a zombie. A killed child nobody has reaped yet still shows
    /// up as a zombie, but it is no longer running anything.
    fn is_running(pid: &str) -> bool {
        let out = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output()
            .expect("ps");
        let stat = String::from_utf8_lossy(&out.stdout);
        let stat = stat.trim();
        !stat.is_empty() && !stat.starts_with('Z')
    }

    #[tokio::test]
    async fn a_child_still_running_at_the_limit_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");

        let started = Instant::now();
        let outcome = run_bounded(sleeper(&pid_file, 30), Duration::from_millis(500), None)
            .await
            .unwrap();

        assert!(matches!(outcome, Bounded::TimedOut), "got {outcome:?}");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "returned at the limit, not when the child finished"
        );
        let pid = read_pid(&pid_file).await;
        assert!(!is_running(&pid), "pid {pid} outlived its limit");
    }

    #[tokio::test]
    async fn what_a_child_started_is_killed_with_it_at_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let helper_pid = dir.path().join("helper");
        let mut command = tokio::process::Command::new("sh");
        command.arg("-c").arg(format!(
            "( while :; do sleep 0.1; done ) & echo $! > '{}'; wait",
            helper_pid.display()
        ));

        let outcome = run_bounded(command, Duration::from_millis(500), None)
            .await
            .unwrap();

        assert!(matches!(outcome, Bounded::TimedOut), "got {outcome:?}");
        let helper = read_pid(&helper_pid).await;
        for _ in 0..100 {
            if !is_running(&helper) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let _ = std::process::Command::new("kill")
            .args(["-9", &helper])
            .status();
        panic!("pid {helper}, started by the child, outlived its limit");
    }

    #[tokio::test]
    async fn dropping_the_wait_kills_the_child() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");

        // The outer timeout drops `run_bounded` mid-wait, the way a request
        // that goes away drops its handler.
        let dropped = tokio::time::timeout(
            Duration::from_millis(500),
            run_bounded(sleeper(&pid_file, 30), Duration::from_secs(60), None),
        )
        .await;
        assert!(dropped.is_err(), "the wait should still have been pending");

        let pid = read_pid(&pid_file).await;
        // The kill is sent on drop; give the signal a moment to land.
        for _ in 0..50 {
            if !is_running(&pid) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("pid {pid} outlived the request that started it");
    }

    #[tokio::test]
    async fn a_child_that_finishes_in_time_reports_its_exit_and_stderr() {
        let mut command = tokio::process::Command::new("sh");
        command.arg("-c").arg("echo oops >&2; exit 3");

        let outcome = run_bounded(command, Duration::from_secs(10), None)
            .await
            .unwrap();

        let Bounded::Exited { status, stderr } = outcome else {
            panic!("got {outcome:?}");
        };
        assert_eq!(status.code(), Some(3));
        assert_eq!(stderr, b"oops\n");
    }

    #[tokio::test]
    async fn a_child_writing_more_than_a_pipe_holds_is_not_mistaken_for_a_hang() {
        // 1 MiB of stderr is far past a pipe buffer: unless stderr is drained
        // while waiting, the child blocks writing and never exits.
        let mut command = tokio::process::Command::new("sh");
        command
            .arg("-c")
            .arg("head -c 1048576 /dev/zero | tr '\\0' x >&2");

        let outcome = run_bounded(command, Duration::from_secs(10), None)
            .await
            .unwrap();

        let Bounded::Exited { status, stderr } = outcome else {
            panic!("got {outcome:?}");
        };
        assert!(status.success());
        assert_eq!(stderr.len(), 1_048_576);
    }

    #[tokio::test]
    async fn a_scratch_root_is_removed_with_what_a_killed_child_left_in_it() {
        let base = tempfile::tempdir().unwrap();
        let scratch = ScratchRoot::new(base.path()).unwrap();
        let root = scratch.path().to_path_buf();
        let pid_file = base.path().join("pid");
        let mut command = sleeper(&pid_file, 30);
        command.env("TMPDIR", &root);

        let outcome = run_bounded(command, Duration::from_millis(300), Some(scratch))
            .await
            .unwrap();

        assert!(matches!(outcome, Bounded::TimedOut));
        assert!(!root.exists(), "the scratch root outlived its child");
        assert!(!is_running(&read_pid(&pid_file).await));
    }

    #[tokio::test]
    async fn a_dropped_run_removes_its_scratch_root_only_after_the_child() {
        let base = tempfile::tempdir().unwrap();
        let scratch = ScratchRoot::new(base.path()).unwrap();
        let root = scratch.path().to_path_buf();
        let pid_file = base.path().join("pid");

        let dropped = tokio::time::timeout(
            Duration::from_millis(300),
            run_bounded(
                sleeper(&pid_file, 30),
                Duration::from_secs(60),
                Some(scratch),
            ),
        )
        .await;
        assert!(dropped.is_err(), "the run should still have been going");

        let pid = read_pid(&pid_file).await;
        for _ in 0..100 {
            if !root.exists() {
                // Removal waits for the child, so by now it must be gone.
                assert!(!is_running(&pid), "pid {pid} outlived its scratch root");
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the scratch root outlived the dropped run");
    }

    fn fake_worker(dir: &Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("fake-worker.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn run_request(dir: &Path) -> RunRequest {
        RunRequest {
            job_id: "job-1".into(),
            workflow_url: "file:///wf.yml".into(),
            metadata_path: "file:///md".into(),
            variables: Default::default(),
            previous_job_id: None,
            start_node_id: None,
            cancel_flag_uri: format!("file://{}", dir.join("cancel").display()),
        }
    }

    #[tokio::test]
    async fn a_dropped_run_kills_its_worker_and_removes_its_work_root() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let pid_file = dir.path().join("pid");
        let worker = fake_worker(
            dir.path(),
            &format!(
                r#": > "$FLOW_RUNTIME_WORKING_DIRECTORY/blob"; echo $$ > '{}'; exec sleep 30"#,
                pid_file.display()
            ),
        );
        let req = run_request(dir.path());

        let resolver = Arc::new(StorageResolver::new());
        let dropped = tokio::time::timeout(
            Duration::from_millis(500),
            serve_run(&worker, &work_base, &resolver, &req),
        )
        .await;
        assert!(dropped.is_err(), "the run should still have been going");

        let pid = read_pid(&pid_file).await;
        for _ in 0..100 {
            if is_empty(&work_base) {
                assert!(!is_running(&pid), "pid {pid} outlived its work root");
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the work root outlived the dropped run");
    }

    fn is_empty(dir: &Path) -> bool {
        std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
    }

    #[tokio::test]
    async fn a_run_whose_cancel_flag_appears_is_cancelled_and_cleaned_up() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let pid_file = dir.path().join("pid");
        let worker = fake_worker(
            dir.path(),
            &format!("echo $$ > '{}'; exec sleep 30", pid_file.display()),
        );
        let req = run_request(dir.path());

        let run = tokio::spawn({
            let (worker, work_base, req) = (worker.clone(), work_base.clone(), req.clone());
            async move {
                let resolver = Arc::new(StorageResolver::new());
                serve_run(&worker, &work_base, &resolver, &req).await
            }
        });
        let pid = read_pid(&pid_file).await;
        std::fs::write(dir.path().join("cancel"), b"").unwrap();
        let (status, body) = tokio::time::timeout(Duration::from_secs(10), run)
            .await
            .expect("the cancel was seen")
            .unwrap();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "CANCELLED");
        assert!(is_empty(&work_base));
        assert!(!is_running(&pid));
    }

    async fn read_lines(path: &Path, n: usize) -> Vec<String> {
        for _ in 0..100 {
            if let Ok(text) = std::fs::read_to_string(path) {
                let lines: Vec<String> = text.lines().map(str::to_string).collect();
                if lines.len() >= n && text.ends_with('\n') {
                    return lines;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!(
            "{path:?} never had {n} lines: {:?}",
            std::fs::read_to_string(path)
        );
    }

    async fn eventually(what: &str, done: impl Fn() -> bool) {
        for _ in 0..100 {
            if done() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{what}");
    }

    /// Serve `req` on a task, which drops the run when aborted.
    fn start_run(
        worker: &str,
        work_base: &Path,
        req: &RunRequest,
    ) -> tokio::task::JoinHandle<(StatusCode, Value)> {
        let (worker, work_base, req) = (worker.to_string(), work_base.to_path_buf(), req.clone());
        tokio::spawn(async move {
            let resolver = Arc::new(StorageResolver::new());
            serve_run(&worker, &work_base, &resolver, &req).await
        })
    }

    #[tokio::test]
    async fn a_retry_with_the_same_job_id_keeps_its_files_after_the_first_run_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let runs = dir.path().join("runs");
        let worker = fake_worker(
            dir.path(),
            &format!(
                r#"R="$FLOW_RUNTIME_WORKING_DIRECTORY"; touch "$R/blob"; echo "$$ $R" >> '{}'; exec sleep 30"#,
                runs.display()
            ),
        );
        let req = run_request(dir.path());

        let first = start_run(&worker, &work_base, &req);
        let first_pid = read_lines(&runs, 1).await[0]
            .split_once(' ')
            .unwrap()
            .0
            .to_string();
        first.abort();
        let retry = start_run(&worker, &work_base, &req);

        let runs = read_lines(&runs, 2).await;
        let (retry_pid, retry_root) = runs[1].split_once(' ').unwrap();
        eventually("the first run's worker outlived its request", || {
            !is_running(&first_pid)
        })
        .await;
        tokio::time::sleep(Duration::from_millis(300)).await;

        assert!(!retry.is_finished(), "the retry should still be running");
        assert!(is_running(retry_pid), "the retry's worker was stopped");
        assert!(
            Path::new(retry_root).join("blob").exists(),
            "the retry's files were removed while it ran"
        );
        retry.abort();
    }

    /// A worker that starts a background process writing into its work root,
    /// recording the root's path and the background process's pid.
    fn worker_with_a_background_writer(dir: &Path, root_file: &Path, helper_pid: &Path) -> String {
        fake_worker(
            dir,
            &format!(
                r#"R="$FLOW_RUNTIME_WORKING_DIRECTORY"; echo "$R" > '{}'; ( while :; do mkdir -p "$R"; date >> "$R/out"; sleep 0.1; done ) & echo $! > '{}'; wait"#,
                root_file.display(),
                helper_pid.display()
            ),
        )
    }

    /// Kills the pid when dropped, so a failing test does not leave it writing.
    struct KillOnDrop(String);

    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            let _ = std::process::Command::new("kill")
                .args(["-9", &self.0])
                .stderr(std::process::Stdio::null())
                .status();
        }
    }

    async fn assert_stopped_and_gone(helper: &KillOnDrop, root: &Path) {
        let helper = &helper.0;
        eventually(
            &format!("pid {helper}, started by the worker, outlived the run"),
            || !is_running(helper),
        )
        .await;
        eventually("the work root outlived the run", || !root.exists()).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!root.exists(), "the work root came back after the run");
    }

    #[tokio::test]
    async fn a_dropped_run_stops_what_its_worker_started_in_the_background() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let (root_file, helper_pid) = (dir.path().join("root"), dir.path().join("helper"));
        let worker = worker_with_a_background_writer(dir.path(), &root_file, &helper_pid);

        let run = start_run(&worker, &work_base, &run_request(dir.path()));
        let helper = KillOnDrop(read_pid(&helper_pid).await);
        let root = PathBuf::from(read_lines(&root_file, 1).await.remove(0));
        run.abort();

        assert_stopped_and_gone(&helper, &root).await;
    }

    #[tokio::test]
    async fn a_cancelled_run_stops_what_its_worker_started_in_the_background() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let (root_file, helper_pid) = (dir.path().join("root"), dir.path().join("helper"));
        let worker = worker_with_a_background_writer(dir.path(), &root_file, &helper_pid);

        let run = start_run(&worker, &work_base, &run_request(dir.path()));
        let helper = KillOnDrop(read_pid(&helper_pid).await);
        let root = PathBuf::from(read_lines(&root_file, 1).await.remove(0));
        std::fs::write(dir.path().join("cancel"), b"").unwrap();
        let (status, body) = tokio::time::timeout(Duration::from_secs(10), run)
            .await
            .expect("the cancel was seen")
            .unwrap();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "CANCELLED");
        assert_stopped_and_gone(&helper, &root).await;
    }

    #[tokio::test]
    async fn a_worker_that_exits_after_its_cancel_flag_appears_is_completed() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let worker = fake_worker(dir.path(), "sleep 1; exit 0");

        let run = start_run(&worker, &work_base, &run_request(dir.path()));
        tokio::time::sleep(Duration::from_millis(500)).await;
        std::fs::write(dir.path().join("cancel"), b"").unwrap();
        let (status, body) = tokio::time::timeout(Duration::from_secs(10), run)
            .await
            .expect("the run ended")
            .unwrap();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "COMPLETED");
        assert!(is_empty(&work_base));
    }

    #[tokio::test]
    async fn a_run_whose_worker_fails_reports_its_exit_and_is_cleaned_up() {
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        let worker = fake_worker(dir.path(), "exit 3");
        let req = run_request(dir.path());

        let resolver = Arc::new(StorageResolver::new());
        let (status, body) = serve_run(&worker, &work_base, &resolver, &req).await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["status"], "FAILED");
        assert!(
            body["error"].as_str().unwrap().starts_with("worker exit:"),
            "{body}"
        );
        assert!(is_empty(&work_base));
    }
}

#[cfg(all(test, feature = "new-geometry"))]
mod render_view_args_tests {
    use super::*;

    fn tiles_request() -> RenderViewRequest {
        RenderViewRequest {
            input_uri: "gs://b/in.jsonl.zst".to_string(),
            output_uri: "gs://b/out".to_string(),
            report_url: "gs://b/out/report.json".to_string(),
            name: "view".to_string(),
            shape: "tiles".to_string(),
            row: None,
            filter: None,
            draco: true,
            texel_size: 0.0,
            texture_codec: "jpeg".to_string(),
            target_tile_size: 1_048_576,
            min_zoom: 0,
            max_zoom: 15,
            extent: 4096,
            max_tile_bytes: 500_000,
            tiles_url: None,
        }
    }

    /// The API sends `tiles_url` only once it knows the field; a body without
    /// it must still deserialize, so the API and worker deploy in either order.
    #[test]
    fn a_request_without_a_tiles_url_still_deserializes() {
        let body = serde_json::json!({
            "input_uri": "gs://b/in.jsonl.zst",
            "output_uri": "gs://b/out",
            "report_url": "gs://b/out/report.json",
            "name": "view",
            "shape": "tiles",
            "draco": true,
            "texel_size": 0.0,
            "texture_codec": "jpeg",
            "target_tile_size": 1_048_576,
            "min_zoom": 0,
            "max_zoom": 15,
            "extent": 4096,
            "max_tile_bytes": 500_000,
        });
        let req: RenderViewRequest = serde_json::from_value(body).expect("deserializes");
        assert_eq!(req.tiles_url, None);
    }

    #[test]
    fn a_tiles_url_reaches_the_validated_args() {
        let url = "https://example.com/views/v/{z}/{x}/{y}.mvt";
        let mut req = tiles_request();
        req.tiles_url = Some(url.to_string());
        let argv = std::iter::once("render-view".to_string())
            .chain(build_render_view_args(&req).into_iter().skip(1))
            .collect();
        let parsed = parse_argv(argv).expect("built args must pass validation");
        assert_eq!(parsed.tiles_url.as_deref(), Some(url));
    }

    #[test]
    fn a_tiles_request_becomes_the_subcommand_line() {
        let mut req = tiles_request();
        req.filter = Some("foo > 1".to_string());
        let args = build_render_view_args(&req);
        assert_eq!(args[0], "render-view");
        assert!(args.contains(&"--shape".to_string()));
        assert!(args.contains(&"tiles".to_string()));
        assert!(!args.contains(&"--row".to_string()), "tiles carries no row");
        // Draco is on by default in the subcommand, so the opt-out must be absent.
        assert!(!args.contains(&"--no-draco".to_string()));
    }

    /// The command line the wrapper builds, as the subcommand itself parses it.
    fn round_trip(
        req: &RenderViewRequest,
    ) -> Result<crate::render_view::args::RenderViewArgs, String> {
        let matches = crate::render_view::build_render_view_command()
            .try_get_matches_from(build_render_view_args(req))
            .map_err(|e| e.to_string())?;
        crate::render_view::args::parse(matches)
    }

    #[test]
    fn a_filter_reaches_the_subcommand_unchanged() {
        // A filter is the user's own expression, so it can start with anything,
        // including the `-` that would otherwise read as the next flag.
        for filter in ["foo > 1", "-attributes.x < 0", "--x", "-"] {
            let mut req = tiles_request();
            req.filter = Some(filter.to_string());
            let parsed = round_trip(&req).unwrap_or_else(|e| panic!("{filter:?}: {e}"));
            assert_eq!(parsed.filter.as_deref(), Some(filter));
        }
    }

    #[test]
    fn draco_off_becomes_the_opt_out_flag() {
        let mut req = tiles_request();
        req.draco = false;
        let args = build_render_view_args(&req);
        assert!(args.contains(&"--no-draco".to_string()));
    }

    #[test]
    fn a_gltf_request_carries_its_row_and_no_filter() {
        let mut req = tiles_request();
        req.shape = "gltf".to_string();
        req.row = Some(4);
        let args = build_render_view_args(&req);
        assert!(args.contains(&"--row".to_string()));
        assert!(args.contains(&"4".to_string()));
        assert!(!args.contains(&"--filter".to_string()));
    }

    /// Parses `argv` (as `try_get_matches_from` would see it, program name
    /// included) all the way through `render_view::args::parse`, which is
    /// where all four validation rules actually live (shape/row/filter
    /// combinations, min-zoom vs. max-zoom). Stopping at
    /// `try_get_matches_from` would pass even if the route built argv that
    /// `parse` rejects.
    fn parse_argv(argv: Vec<String>) -> Result<crate::render_view::args::RenderViewArgs, String> {
        let matches = crate::render_view::build_render_view_command()
            .try_get_matches_from(argv)
            .map_err(|e| e.to_string())?;
        crate::render_view::args::parse(matches)
    }

    #[test]
    fn a_tiles_request_round_trips_through_the_validator() {
        let mut req = tiles_request();
        req.filter = Some("foo > 1".to_string());
        let args = build_render_view_args(&req);
        let argv = std::iter::once("render-view".to_string())
            .chain(args.into_iter().skip(1))
            .collect();
        let parsed = parse_argv(argv);
        assert!(
            parsed.is_ok(),
            "built args must pass validation: {parsed:?}"
        );
    }

    #[test]
    fn a_gltf_request_round_trips_through_the_validator() {
        // Validation is where a shape mismatch actually bites (`gltf`
        // requires `row` and rejects `filter`), and the tiles case above
        // exercises none of that: it never gets exercised if every seam test
        // only ever builds a tiles request.
        let mut req = tiles_request();
        req.shape = "gltf".to_string();
        req.row = Some(4);
        let args = build_render_view_args(&req);
        let argv = std::iter::once("render-view".to_string())
            .chain(args.into_iter().skip(1))
            .collect();
        let parsed = parse_argv(argv);
        assert!(
            parsed.is_ok(),
            "built args must pass validation: {parsed:?}"
        );
    }
}

#[cfg(all(test, unix, feature = "new-geometry"))]
mod serve_render_view_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    /// A stand-in for `reearth-flow-worker` that runs `body` with the render's
    /// arguments, `$report` set to the local path of `--report-url`.
    fn fake_worker(dir: &Path, body: &str) -> String {
        let path = dir.join("fake-worker.sh");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 while [ $# -gt 0 ]; do\n\
                 [ \"$1\" = --report-url ] && report=\"${{2#file://}}\"\n\
                 shift\n\
                 done\n\
                 {body}\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    fn request(dir: &Path) -> RenderViewRequest {
        RenderViewRequest {
            input_uri: format!("file://{}", dir.join("in.jsonl").display()),
            output_uri: format!("file://{}", dir.join("out").display()),
            report_url: format!("file://{}", dir.join("report.json").display()),
            name: "view".to_string(),
            shape: "tiles".to_string(),
            row: None,
            filter: Some("attributes.x > 1".to_string()),
            draco: true,
            texel_size: 0.0,
            texture_codec: "jpeg".to_string(),
            target_tile_size: 1_048_576,
            min_zoom: 0,
            max_zoom: 2,
            extent: 4096,
            max_tile_bytes: 2_000_000,
            tiles_url: None,
        }
    }

    fn read_report(dir: &Path) -> Value {
        let raw = std::fs::read_to_string(dir.join("report.json")).expect("a report was written");
        serde_json::from_str(&raw).unwrap()
    }

    #[tokio::test]
    async fn a_render_stopped_at_the_limit_leaves_a_failed_report() {
        let dir = tempfile::tempdir().unwrap();
        let worker = fake_worker(dir.path(), "exec sleep 30");

        let (status, body) = serve_render_view(
            &worker,
            dir.path(),
            &StorageResolver::new(),
            &request(dir.path()),
            Duration::from_millis(300),
            Duration::from_secs(5),
        )
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["status"], "FAILED");

        // The report is what the API shows the user, so the reason has to be
        // there and not only in the response: a stopped render writes nothing.
        let report = read_report(dir.path());
        assert_eq!(report["version"], 1);
        assert_eq!(report["status"], "failed");
        assert_eq!(report["shape"], "tiles");
        assert_eq!(report["filter"], "attributes.x > 1");
        let error = report["error"].as_str().unwrap();
        assert!(error.contains("did not finish within"), "{error}");
        assert_eq!(body["error"], error);
    }

    #[tokio::test]
    async fn a_report_the_render_wrote_before_it_was_stopped_is_kept() {
        // The render finished its work and wrote its own report, then was
        // stopped before it exited. Its report is the better account.
        let dir = tempfile::tempdir().unwrap();
        let worker = fake_worker(
            dir.path(),
            r#"echo '{"version":1,"status":"ready"}' > "$report"; exec sleep 30"#,
        );

        let (status, _) = serve_render_view(
            &worker,
            dir.path(),
            &StorageResolver::new(),
            &request(dir.path()),
            Duration::from_secs(1),
            Duration::from_secs(5),
        )
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(read_report(dir.path())["status"], "ready");
    }

    #[tokio::test]
    async fn a_dropped_render_leaves_no_scratch_behind_even_while_writing() {
        // A render still writing into its scratch root when its request goes
        // away must not leave the root behind. Repeated, so that a removal
        // racing the child's last writes would show up if it could happen.
        let dir = tempfile::tempdir().unwrap();
        let work_base = dir.path().join("work");
        std::fs::create_dir_all(&work_base).unwrap();
        // Shell builtins only, so every write comes from the child itself and
        // not from a grandchild that killing the child would not stop.
        let worker = fake_worker(
            dir.path(),
            r#"i=0; while :; do : > "$TMPDIR/f$i"; i=$((i+1)); done"#,
        );

        for _ in 0..30 {
            let dropped = tokio::time::timeout(
                Duration::from_millis(50),
                serve_render_view(
                    &worker,
                    &work_base,
                    &StorageResolver::new(),
                    &request(dir.path()),
                    Duration::from_secs(60),
                    Duration::from_secs(5),
                ),
            )
            .await;
            assert!(
                dropped.is_err(),
                "the render should still have been running"
            );
        }

        // Clean-up may finish shortly after the drop, but it must finish.
        for _ in 0..100 {
            if std::fs::read_dir(&work_base).unwrap().next().is_none() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let left: Vec<_> = std::fs::read_dir(&work_base)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        panic!("scratch roots left behind: {left:?}");
    }

    #[tokio::test]
    async fn a_stopped_render_answers_in_time_even_when_storage_hangs() {
        // Storage that accepts a connection and never answers. Each storage
        // call would wait out its own timeout and retries, well past the API's
        // wait, so recording the outcome has to give up on its own budget.
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = silent.local_addr().unwrap();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = silent.accept().await {
                held.push(socket);
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let worker = fake_worker(dir.path(), "exec sleep 30");
        let mut req = request(dir.path());
        req.report_url = format!("http://{addr}/report.json");

        let started = std::time::Instant::now();
        let answered = tokio::time::timeout(
            Duration::from_secs(20),
            serve_render_view(
                &worker,
                dir.path(),
                &StorageResolver::new(),
                &req,
                Duration::from_millis(300),
                Duration::from_millis(500),
            ),
        )
        .await;

        let (status, body) = answered.expect("answered within the limit and the report budget");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("did not finish within")
        );
    }

    #[tokio::test]
    async fn a_render_that_finishes_in_time_is_completed_and_its_report_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let worker = fake_worker(
            dir.path(),
            r#"echo '{"version":1,"status":"empty"}' > "$report""#,
        );

        let (status, body) = serve_render_view(
            &worker,
            dir.path(),
            &StorageResolver::new(),
            &request(dir.path()),
            Duration::from_secs(10),
            Duration::from_secs(5),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "COMPLETED");
        assert_eq!(read_report(dir.path())["status"], "empty");
    }

    /// Run a fake render that ends with `body` well inside its limit, and
    /// return the answer and the report it left.
    async fn render_ending_with(body: &str) -> ((StatusCode, Value), Value) {
        let dir = tempfile::tempdir().unwrap();
        let worker = fake_worker(dir.path(), body);
        let answer = serve_render_view(
            &worker,
            dir.path(),
            &StorageResolver::new(),
            &request(dir.path()),
            Duration::from_secs(10),
            Duration::from_secs(5),
        )
        .await;
        (answer, read_report(dir.path()))
    }

    #[tokio::test]
    async fn a_render_that_fails_without_a_report_is_given_one() {
        let ((status, body), report) =
            render_ending_with("echo 'cannot create tokio runtime' >&2; exit 1").await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        // The answer keeps the stderr for the log; the report says it plainly.
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("cannot create tokio runtime")
        );
        assert_eq!(report["status"], "failed");
        assert_eq!(report["filter"], "attributes.x > 1");
        assert_eq!(
            report["error"],
            "the render failed before it could record why"
        );
    }

    #[tokio::test]
    async fn a_failed_render_keeps_the_report_it_wrote() {
        let ((status, _), report) = render_ending_with(
            r#"echo '{"version":1,"status":"failed","error":"bad ring"}' > "$report"; exit 1"#,
        )
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(report["error"], "bad ring");
    }

    #[tokio::test]
    async fn a_render_killed_from_outside_is_reported_as_out_of_memory() {
        let ((status, _), report) = render_ending_with("kill -KILL $$").await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(report["status"], "failed");
        let error = report["error"].as_str().unwrap();
        assert!(error.contains("ran out of memory"), "{error}");
    }

    #[tokio::test]
    async fn a_render_that_aborts_is_reported_as_a_crash() {
        // A panic aborts the process in release builds.
        let ((status, _), report) = render_ending_with("kill -ABRT $$").await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(report["error"], "the renderer crashed");
    }

    #[tokio::test]
    async fn a_render_stopped_by_another_signal_is_not_reported_as_a_crash() {
        let ((_, _), report) = render_ending_with("kill -TERM $$").await;

        assert_eq!(report["error"], "the render was stopped");
    }

    #[tokio::test]
    async fn a_render_that_cannot_be_started_is_given_a_report() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-such-worker").display().to_string();

        let (status, _) = serve_render_view(
            &missing,
            dir.path(),
            &StorageResolver::new(),
            &request(dir.path()),
            Duration::from_secs(10),
            Duration::from_secs(5),
        )
        .await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(read_report(dir.path())["error"], START_FAILED);
    }

    #[test]
    fn only_a_confirmed_missing_report_is_written() {
        let not_found = object_store::Error::NotFound {
            path: "report.json".to_string(),
            source: "missing".into(),
        };
        assert_eq!(report_missing(Err(not_found)), Ok(true));

        // A storage error says nothing about whether the render wrote one.
        let unavailable = object_store::Error::Generic {
            store: "gcs",
            source: "503 Service Unavailable".into(),
        };
        assert!(report_missing(Err(unavailable)).is_err());
    }
}
