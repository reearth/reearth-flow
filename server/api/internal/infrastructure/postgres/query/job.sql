-- name: GetJob :one
SELECT * FROM jobs WHERE id = $1;

-- name: ListJobsByIDs :many
SELECT * FROM jobs WHERE id = ANY($1::text[]);

-- name: UpsertJob :exec
INSERT INTO jobs (
  id, workspace_id, deployment_id, project_id, project_version,
  gcp_job_id, logs_url, worker_logs_url, user_facing_logs_url,
  status, batch_status, worker_status,
  started_at, completed_at, metadata_url, output_urls, debug, parameters, mode,
  trigger_id, scheduled_at, origin, run_by, notification_url, notified_at, artifacts_pending,
  workflow_url, failure_reason
) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28)
ON CONFLICT (id) DO UPDATE SET
  workspace_id         = EXCLUDED.workspace_id,
  deployment_id        = EXCLUDED.deployment_id,
  project_id           = EXCLUDED.project_id,
  project_version      = EXCLUDED.project_version,
  gcp_job_id           = EXCLUDED.gcp_job_id,
  logs_url             = EXCLUDED.logs_url,
  worker_logs_url      = EXCLUDED.worker_logs_url,
  user_facing_logs_url = EXCLUDED.user_facing_logs_url,
  status               = EXCLUDED.status,
  batch_status         = EXCLUDED.batch_status,
  worker_status        = EXCLUDED.worker_status,
  started_at           = EXCLUDED.started_at,
  completed_at         = EXCLUDED.completed_at,
  metadata_url         = EXCLUDED.metadata_url,
  output_urls          = EXCLUDED.output_urls,
  debug                = EXCLUDED.debug,
  parameters           = EXCLUDED.parameters,
  mode                 = EXCLUDED.mode,
  trigger_id           = EXCLUDED.trigger_id,
  scheduled_at         = EXCLUDED.scheduled_at,
  origin               = EXCLUDED.origin,
  run_by               = EXCLUDED.run_by,
  notification_url     = EXCLUDED.notification_url,
  notified_at          = EXCLUDED.notified_at,
  artifacts_pending    = EXCLUDED.artifacts_pending,
  workflow_url         = EXCLUDED.workflow_url,
  failure_reason       = EXCLUDED.failure_reason;

-- name: SaveJobIfNotTerminal :execrows
-- UpsertJob unless the stored status (computed Status() at last save) is terminal; 0 rows = lost.
INSERT INTO jobs (
  id, workspace_id, deployment_id, project_id, project_version,
  gcp_job_id, logs_url, worker_logs_url, user_facing_logs_url,
  status, batch_status, worker_status,
  started_at, completed_at, metadata_url, output_urls, debug, parameters, mode,
  trigger_id, scheduled_at, origin, run_by, notification_url, notified_at, artifacts_pending,
  workflow_url, failure_reason
) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,$27,$28)
ON CONFLICT (id) DO UPDATE SET
  workspace_id         = EXCLUDED.workspace_id,
  deployment_id        = EXCLUDED.deployment_id,
  project_id           = EXCLUDED.project_id,
  project_version      = EXCLUDED.project_version,
  gcp_job_id           = EXCLUDED.gcp_job_id,
  logs_url             = EXCLUDED.logs_url,
  worker_logs_url      = EXCLUDED.worker_logs_url,
  user_facing_logs_url = EXCLUDED.user_facing_logs_url,
  status               = EXCLUDED.status,
  batch_status         = EXCLUDED.batch_status,
  worker_status        = EXCLUDED.worker_status,
  started_at           = EXCLUDED.started_at,
  completed_at         = EXCLUDED.completed_at,
  metadata_url         = EXCLUDED.metadata_url,
  output_urls          = EXCLUDED.output_urls,
  debug                = EXCLUDED.debug,
  parameters           = EXCLUDED.parameters,
  mode                 = EXCLUDED.mode,
  trigger_id           = EXCLUDED.trigger_id,
  scheduled_at         = EXCLUDED.scheduled_at,
  origin               = EXCLUDED.origin,
  run_by               = EXCLUDED.run_by,
  notification_url     = EXCLUDED.notification_url,
  notified_at          = EXCLUDED.notified_at,
  artifacts_pending    = EXCLUDED.artifacts_pending,
  workflow_url         = EXCLUDED.workflow_url,
  failure_reason       = EXCLUDED.failure_reason
WHERE jobs.status NOT IN ('COMPLETED', 'FAILED', 'CANCELLED');

-- name: GetJobByScheduledRun :one
-- The job a time-driven trigger started for one scheduled time.
SELECT * FROM jobs WHERE trigger_id = $1 AND scheduled_at = $2;

-- name: DeleteJob :exec
DELETE FROM jobs WHERE id = $1;

-- name: DeleteJobsByProject :exec
DELETE FROM jobs WHERE project_id = $1 AND debug = true;

-- name: CountRunningJobsByWorkspace :one
-- Pending and running debug runs started at or after the given time.
-- Preview-schema probes are not runs; legacy rows predate the mode column and
-- hold an empty mode.
SELECT count(*) FROM jobs
WHERE workspace_id = $1
  AND started_at >= $2
  AND status IN ('PENDING', 'RUNNING')
  AND debug = true
  AND mode <> 'preview-schema';

-- name: ListRunningJobsByWorkspace :many
-- The jobs CountRunningJobsByWorkspace counts, oldest first.
SELECT * FROM jobs
WHERE workspace_id = $1
  AND started_at >= $2
  AND status IN ('PENDING', 'RUNNING')
  AND debug = true
  AND mode <> 'preview-schema'
ORDER BY started_at;

-- name: ClaimJobNotification :execrows
-- Takes the webhook delivery unless it was sent or another claim is still live.
UPDATE jobs SET notify_claimed_until = sqlc.arg(until)::timestamptz
WHERE id = sqlc.arg(id) AND notified_at IS NULL
  AND (notify_claimed_until IS NULL OR notify_claimed_until < sqlc.arg(now)::timestamptz);

-- name: MarkJobNotified :exec
-- The claim is held for good, so a stale job save that clears notified_at cannot make it claimable again.
UPDATE jobs SET notified_at = $2, notify_claimed_until = '9999-12-31T00:00:00Z' WHERE id = $1;

-- name: ListJobIDsToReconcile :many
-- Jobs started at or after since that are unfinished, or finished owing outputs or a webhook not held for a retry; never swept first, then least recently swept.
SELECT j.id FROM jobs j
LEFT JOIN job_sweeps s ON s.job_id = j.id
WHERE j.started_at >= sqlc.arg(since)::timestamptz
  AND (j.status NOT IN ('COMPLETED', 'FAILED', 'CANCELLED')
       OR j.artifacts_pending
       OR (j.notification_url IS NOT NULL AND j.notified_at IS NULL
           AND (j.notify_claimed_until IS NULL OR j.notify_claimed_until < sqlc.arg(now)::timestamptz)))
ORDER BY s.swept_at NULLS FIRST, j.started_at
LIMIT sqlc.arg(max_jobs);

-- name: MarkJobSwept :exec
INSERT INTO job_sweeps (job_id, swept_at) VALUES ($1, $2)
ON CONFLICT (job_id) DO UPDATE SET swept_at = EXCLUDED.swept_at;

-- name: DeferJobNotification :exec
-- Holds an unsent webhook until the given time, so no instance retries it sooner; a longer claim, such as a sent webhook's, is kept.
UPDATE jobs SET notify_claimed_until = GREATEST(COALESCE(notify_claimed_until, sqlc.arg(until)::timestamptz), sqlc.arg(until)::timestamptz)
WHERE id = sqlc.arg(id) AND notified_at IS NULL;
