-- name: ClaimViewRender :one
INSERT INTO view_render_claims (job_id, file_id, view_key, holder, started_at, expires_at)
VALUES (@job_id, @file_id, @view_key, @holder, now(), now() + make_interval(secs => @lifetime_seconds::float8))
ON CONFLICT (job_id, file_id, view_key) DO UPDATE SET
  holder     = EXCLUDED.holder,
  started_at = EXCLUDED.started_at,
  expires_at = EXCLUDED.expires_at
WHERE view_render_claims.expires_at <= now()
RETURNING holder;

-- name: FindLiveViewRender :one
SELECT started_at, expires_at FROM view_render_claims
WHERE job_id = @job_id AND file_id = @file_id AND view_key = @view_key AND expires_at > now();

-- name: ReleaseViewRender :exec
DELETE FROM view_render_claims
WHERE job_id = @job_id AND file_id = @file_id AND view_key = @view_key AND holder = @holder;
