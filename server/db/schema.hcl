schema "public" {}

table "config" {
  schema = schema.public
  column "id" {
    type    = integer
    default = 1
  }
  column "migration" {
    type    = bigint
    default = 0
  }
  column "auth_cert" {
    type = text
    null = true
  }
  column "auth_key" {
    type = text
    null = true
  }
  primary_key {
    columns = [column.id]
  }
  check "config_singleton" {
    expr = "id = 1"
  }
}

table "triggers" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "deployment_id" {
    type = text
  }
  column "description" {
    type    = text
    default = ""
  }
  column "event_source" {
    type = text
  }
  column "time_interval" {
    type = text
    null = true
  }
  // SHA-256 of an API-driven trigger's token; the token itself is never stored.
  column "auth_token_hash" {
    type = text
    null = true
  }
  // The token's last characters, for telling tokens apart. Null for a token
  // saved before tokens were generated.
  column "auth_token_hint" {
    type = text
    null = true
  }
  column "enabled" {
    type    = boolean
    default = false
  }
  column "last_triggered" {
    type = timestamptz
    null = true
  }
  column "variables" {
    type = jsonb
    null = true
  }
  column "created_at" {
    type = timestamptz
  }
  column "updated_at" {
    type = timestamptz
  }

  // The latest refusal of the trigger's scheduled run that no started run has
  // followed yet: when, why, and until when the scheduler retries it (null
  // for a run that is skipped).
  column "last_refused_at" {
    type = timestamptz
    null = true
  }
  column "last_refusal_code" {
    type = text
    null = true
  }
  column "last_refusal_retry_until" {
    type = timestamptz
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "triggers_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "triggers_deployment_id_idx" {
    columns = [column.deployment_id]
  }
  index "triggers_workspace_id_updated_at_idx" {
    on {
      column = column.workspace_id
    }
    on {
      column = column.updated_at
      desc   = true
    }
  }
}

table "parameters" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "project_id" {
    type = text
  }
  column "name" {
    type = text
  }
  column "type" {
    type = text
  }
  column "index" {
    type    = integer
    default = 0
  }
  column "required" {
    type    = boolean
    default = false
  }
  column "public" {
    type    = boolean
    default = false
  }
  column "default_value" {
    type = jsonb
    null = true
  }
  column "config" {
    type = jsonb
    null = true
  }
  column "created_at" {
    type = timestamptz
  }
  column "updated_at" {
    type = timestamptz
  }

  primary_key {
    columns = [column.id]
  }

  index "parameters_project_id_idx" {
    columns = [column.project_id]
  }
}

table "project_accesses" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "project_id" {
    type = text
  }
  column "token" {
    type    = text
    default = ""
  }
  column "is_public" {
    type    = boolean
    default = false
  }

  primary_key {
    columns = [column.id]
  }

  index "project_accesses_project_id_idx" {
    columns = [column.project_id]
    unique  = true
  }
  index "project_accesses_token_idx" {
    columns = [column.token]
  }
}

table "workflows" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "project_id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "url" {
    type    = text
    default = ""
  }

  primary_key {
    columns = [column.id]
  }

  index "workflows_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "workflows_project_id_idx" {
    columns = [column.project_id]
  }
}

table "edge_executions" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "edge_id" {
    type = text
  }
  column "job_id" {
    type = text
  }
  column "intermediate_data_url" {
    type = text
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "edge_executions_job_id_idx" {
    columns = [column.job_id]
  }
  index "edge_executions_job_id_edge_id_idx" {
    columns = [column.job_id, column.edge_id]
  }
}

table "node_executions" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "job_id" {
    type = text
  }
  column "node_id" {
    type = text
  }
  column "status" {
    type    = text
    default = "PENDING"
  }
  column "started_at" {
    type = timestamptz
    null = true
  }
  column "completed_at" {
    type = timestamptz
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "node_executions_job_id_idx" {
    columns = [column.job_id]
  }
  index "node_executions_job_id_node_id_idx" {
    columns = [column.job_id, column.node_id]
  }
}

table "worker_configs" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "machine_type" {
    type = text
    null = true
  }
  column "compute_cpu_milli" {
    type = integer
    null = true
  }
  column "compute_memory_mib" {
    type = integer
    null = true
  }
  column "boot_disk_size_gb" {
    type = integer
    null = true
  }
  column "task_count" {
    type = integer
    null = true
  }
  column "max_concurrency" {
    type = integer
    null = true
  }
  column "thread_pool_size" {
    type = integer
    null = true
  }
  column "channel_buffer_size" {
    type = integer
    null = true
  }
  column "feature_flush_threshold" {
    type = integer
    null = true
  }
  column "node_status_delay_milli" {
    type = integer
    null = true
  }
  column "created_at" {
    type = timestamptz
  }
  column "updated_at" {
    type = timestamptz
  }

  primary_key {
    columns = [column.id]
  }
}

table "deployments" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "project_id" {
    type = text
    null = true
  }
  column "workflow_url" {
    type    = text
    default = ""
  }
  column "description" {
    type    = text
    default = ""
  }
  column "version" {
    type    = text
    default = ""
  }
  column "updated_at" {
    type = timestamptz
  }
  column "head_id" {
    type = text
    null = true
  }
  column "is_head" {
    type    = boolean
    default = false
  }
  column "parameters" {
    type = jsonb
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "deployments_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "deployments_project_id_idx" {
    columns = [column.project_id]
  }
  index "deployments_workspace_id_is_head_idx" {
    columns = [column.workspace_id, column.is_head]
  }
  index "deployments_workspace_id_updated_at_idx" {
    on {
      column = column.workspace_id
    }
    on {
      column = column.updated_at
      desc   = true
    }
  }
}

table "jobs" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "deployment_id" {
    type = text
    null = true
  }
  column "project_id" {
    type = text
    null = true
  }
  column "project_version" {
    type = integer
    null = true
  }
  column "gcp_job_id" {
    type    = text
    default = ""
  }
  column "logs_url" {
    type    = text
    default = ""
  }
  column "worker_logs_url" {
    type    = text
    default = ""
  }
  column "user_facing_logs_url" {
    type    = text
    default = ""
  }
  column "status" {
    type    = text
    default = ""
  }
  column "batch_status" {
    type = text
    null = true
  }
  column "worker_status" {
    type = text
    null = true
  }
  column "started_at" {
    type = timestamptz
  }
  column "completed_at" {
    type = timestamptz
    null = true
  }
  column "metadata_url" {
    type    = text
    default = ""
  }
  column "output_urls" {
    type = jsonb
    null = true
  }
  column "debug" {
    type = boolean
    null = true
  }
  column "parameters" {
    type = jsonb
    null = true
  }
  column "mode" {
    type    = text
    default = ""
  }
  // The scheduled time of a time-driven trigger the job runs for, so a retried
  // call from the scheduler does not start a second job for the same time.
  column "trigger_id" {
    type = text
    null = true
  }
  column "scheduled_at" {
    type = timestamptz
    null = true
  }
  // Where outside Flow the job was started from.
  column "origin" {
    type = jsonb
    null = true
  }
  // The reearth-accounts ID of the user who started the job.
  column "run_by" {
    type = text
    null = true
  }
  // Where the job's completion webhook goes, so any server instance can send it.
  column "notification_url" {
    type = text
    null = true
  }
  // When the completion webhook was delivered; null until it has been.
  column "notified_at" {
    type = timestamptz
    null = true
  }
  // Listing the finished job's outputs failed and is retried on the next reconcile.
  column "artifacts_pending" {
    type    = boolean
    default = false
  }
  // Until when one instance holds the webhook delivery; job saves never write it.
  column "notify_claimed_until" {
    type = timestamptz
    null = true
  }
  // The engine workflow file the job ran; null for jobs from before it was recorded.
  column "workflow_url" {
    type = text
    null = true
  }
  // Why the job failed, in words for its user; null unless it failed.
  column "failure_reason" {
    type = text
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "jobs_trigger_id_scheduled_at_idx" {
    columns = [column.trigger_id, column.scheduled_at]
    unique  = true
  }
  index "jobs_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "jobs_deployment_id_idx" {
    columns = [column.deployment_id]
  }
  index "jobs_project_id_idx" {
    columns = [column.project_id]
  }
  index "jobs_workspace_id_debug_idx" {
    columns = [column.workspace_id, column.debug]
  }
  index "jobs_workspace_id_started_at_idx" {
    on {
      column = column.workspace_id
    }
    on {
      column = column.started_at
      desc   = true
    }
  }
  // Only the jobs the periodic sweep may pick, so it never scans the whole table.
  index "jobs_reconcile_due_idx" {
    columns = [column.started_at]
    where   = "(status NOT IN ('COMPLETED', 'FAILED', 'CANCELLED')) OR artifacts_pending OR ((notification_url IS NOT NULL) AND (notified_at IS NULL))"
  }
}

table "projects" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "workflow_id" {
    type    = text
    default = ""
  }
  column "name" {
    type    = text
    default = ""
  }
  column "description" {
    type    = text
    default = ""
  }
  column "is_archived" {
    type    = boolean
    default = false
  }
  column "is_basic_auth_active" {
    type    = boolean
    default = false
  }
  column "basic_auth_username" {
    type    = text
    default = ""
  }
  column "basic_auth_password" {
    type    = text
    default = ""
  }
  column "shared_token" {
    type = text
    null = true
  }
  column "updated_at" {
    type = timestamptz
  }
  column "is_locked" {
    type    = boolean
    default = false
  }
  column "alias" {
    type = text
  }
  column "visibility" {
    type    = text
    default = "private"
  }
  column "readme" {
    type    = text
    default = ""
  }
  column "license" {
    type    = text
    default = ""
  }
  column "topics" {
    type = jsonb
    null = true
  }
  column "starred_by" {
    type = jsonb
    null = true
  }
  // User IDs; null on projects created before they were recorded.
  column "created_by" {
    type = text
    null = true
  }
  column "updated_by" {
    type = text
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "projects_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "projects_workspace_id_alias_idx" {
    columns = [column.workspace_id, column.alias]
    unique  = true
  }
  index "projects_workspace_id_is_archived_idx" {
    columns = [column.workspace_id, column.is_archived]
  }
  // The projects query's "created by" filter.
  index "projects_workspace_id_created_by_idx" {
    columns = [column.workspace_id, column.created_by]
  }
  index "projects_workspace_id_is_archived_updated_at_idx" {
    on {
      column = column.workspace_id
    }
    on {
      column = column.is_archived
    }
    on {
      column = column.updated_at
      desc   = true
    }
  }
  // Public projects across every workspace, newest first: the internal API's
  // public listing.
  index "projects_visibility_is_archived_updated_at_idx" {
    on {
      column = column.visibility
    }
    on {
      column = column.is_archived
    }
    on {
      column = column.updated_at
      desc   = true
    }
    on {
      column = column.id
      desc   = true
    }
  }
}

table "assets" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "created_at" {
    type = timestamptz
  }
  column "name" {
    type    = text
    default = ""
  }
  column "file_name" {
    type    = text
    default = ""
  }
  column "size" {
    type    = bigint
    default = 0
  }
  column "url" {
    type    = text
    default = ""
  }
  column "content_type" {
    type    = text
    default = ""
  }
  column "uuid" {
    type    = text
    default = ""
  }
  column "flat_files" {
    type    = boolean
    default = false
  }
  column "public" {
    type    = boolean
    default = false
  }
  column "project_id" {
    type = text
    null = true
  }
  column "user_id" {
    type = text
    null = true
  }
  column "integration_id" {
    type = text
    null = true
  }
  column "thread_id" {
    type = text
    null = true
  }
  column "archive_extraction_status" {
    type = text
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "assets_workspace_id_idx" {
    columns = [column.workspace_id]
  }
  index "assets_workspace_id_created_at_idx" {
    on {
      column = column.workspace_id
    }
    on {
      column = column.created_at
      desc   = true
    }
  }
}

table "asset_uploads" {
  schema = schema.public

  column "uuid" {
    type = text
  }
  column "workspace_id" {
    type = text
  }
  column "file_name" {
    type    = text
    default = ""
  }
  column "content_type" {
    type    = text
    default = ""
  }
  column "content_encoding" {
    type    = text
    default = ""
  }
  column "content_length" {
    type    = bigint
    default = 0
  }
  column "expires_at" {
    type = timestamptz
  }

  primary_key {
    columns = [column.uuid]
  }

  index "asset_uploads_workspace_id_idx" {
    columns = [column.workspace_id]
  }
}

# OAuth2 authorization-request state for the reearthx authserver. The repo
# (authserver.Postgres) lives in reearthx; flow owns the schema here via Atlas
# rather than the library's self-managing Init. Columns mirror that Init DDL.
table "auth_requests" {
  schema = schema.public

  column "id" {
    type = text
  }
  column "client_id" {
    type    = text
    default = ""
  }
  column "subject" {
    type    = text
    default = ""
  }
  column "code" {
    type    = text
    default = ""
  }
  column "state" {
    type    = text
    default = ""
  }
  column "response_type" {
    type    = text
    default = ""
  }
  column "scopes" {
    type = jsonb
    null = true
  }
  column "audiences" {
    type = jsonb
    null = true
  }
  column "redirect_uri" {
    type    = text
    default = ""
  }
  column "nonce" {
    type    = text
    default = ""
  }
  column "code_challenge" {
    type = jsonb
    null = true
  }
  column "authorized_at" {
    type = timestamptz
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "auth_requests_code_idx" {
    columns = [column.code]
  }
  index "auth_requests_subject_idx" {
    columns = [column.subject]
  }
}

// Durable node diagnostics: streamed rows from the subscriber plus terminal rows from the job-complete merge.
table "node_diagnostics" {
  schema = schema.public

  column "id" {
    type    = text
    comment = "deterministic, so Pub/Sub redeliveries and repeated terminal merges upsert"
  }
  column "job_id" {
    type = text
  }
  column "workflow_id" {
    type = text
  }
  column "node_id" {
    type    = text
    null    = true
    comment = "NULL for job-level diagnostics"
  }
  column "ts" {
    type = timestamptz
  }
  column "schema" {
    type    = text
    comment = "job-complete.v1 marks a terminal row"
  }
  column "code" {
    type = text
  }
  column "category" {
    type = text
  }
  column "severity" {
    type = text
  }
  column "message" {
    type    = bytea
    comment = "bytea so a U+0000 from feature data round-trips"
  }
  column "effective_disposition" {
    type = text
    null = true
  }
  column "action_type" {
    type = text
    null = true
  }
  column "feature_id" {
    type = text
    null = true
  }
  column "help" {
    type = text
    null = true
  }
  column "source_span_offset" {
    type = bigint
    null = true
  }
  column "source_span_length" {
    type = bigint
    null = true
  }
  column "aggregated_count" {
    type = bigint
    null = true
  }
  column "aggregated_sample_feature_ids" {
    type = sql("text[]")
    null = true
  }

  primary_key {
    columns = [column.id]
  }

  index "node_diagnostics_job_id_node_id_ts_idx" {
    columns = [column.job_id, column.node_id, column.ts]
  }
  index "node_diagnostics_job_id_ts_idx" {
    columns = [column.job_id, column.ts]
  }
}

table "job_diagnostic_summaries" {
  schema = schema.public

  column "job_id" {
    type = text
  }
  column "ts" {
    type = timestamptz
  }
  column "dropped_event_count" {
    type = bigint
  }

  primary_key {
    columns = [column.job_id]
  }
}

// Transient job live data for REEARTH_FLOW_LIVE_BACKEND=postgres, standing in for Redis.
// UNLOGGED: expires within 24h via the subscriber's janitor and is never system-of-record.

table "job_logs" {
  schema   = schema.public
  unlogged = true

  column "id" {
    type = bigserial
  }
  column "job_id" {
    type = text
  }
  column "workflow_id" {
    type = text
  }
  column "node_id" {
    type = text
    null = true
  }
  column "ts" {
    type = timestamptz
  }
  column "level" {
    type = text
  }
  column "message" {
    type = bytea
  }
  column "payload_hash" {
    type    = bytea
    comment = "sha256 of the serialized event; dedupes Pub/Sub redelivery"
  }
  column "created_at" {
    type    = timestamptz
    default = sql("now()")
  }

  primary_key {
    columns = [column.id]
  }

  index "job_logs_job_id_payload_hash_key" {
    unique  = true
    columns = [column.job_id, column.payload_hash]
  }
  // The reader's hot path: one job's logs in a time window, in time order.
  index "job_logs_job_id_ts_idx" {
    columns = [column.job_id, column.ts]
  }
  // Live subscriptions page through one job's logs in insertion order.
  index "job_logs_job_id_id_idx" {
    columns = [column.job_id, column.id]
  }
  // The janitor's retention sweep.
  index "job_logs_created_at_idx" {
    columns = [column.created_at]
  }
}

table "job_user_facing_logs" {
  schema   = schema.public
  unlogged = true

  column "id" {
    type = bigserial
  }
  column "job_id" {
    type = text
  }
  column "workflow_id" {
    type = text
  }
  column "node_id" {
    type = text
    null = true
  }
  column "node_name" {
    type = text
    null = true
  }
  column "ts" {
    type = timestamptz
  }
  column "level" {
    type = text
  }
  column "message" {
    type = bytea
  }
  column "metadata" {
    type = jsonb
    null = true
  }
  column "payload_hash" {
    type    = bytea
    comment = "sha256 of the serialized event; dedupes Pub/Sub redelivery"
  }
  column "created_at" {
    type    = timestamptz
    default = sql("now()")
  }

  primary_key {
    columns = [column.id]
  }

  index "job_user_facing_logs_job_id_payload_hash_key" {
    unique  = true
    columns = [column.job_id, column.payload_hash]
  }
  index "job_user_facing_logs_job_id_ts_idx" {
    columns = [column.job_id, column.ts]
  }
  index "job_user_facing_logs_job_id_id_idx" {
    columns = [column.job_id, column.id]
  }
  index "job_user_facing_logs_created_at_idx" {
    columns = [column.created_at]
  }
}

table "job_diagnostics" {
  schema   = schema.public
  unlogged = true

  column "id" {
    type    = bigserial
    comment = "insertion order; readers return newest first, matching the Redis LPUSH lists"
  }
  column "job_id" {
    type = text
  }
  column "node_id" {
    type    = text
    null    = true
    comment = "NULL for job-level diagnostics (the Redis _job segment)"
  }
  column "data" {
    type = json
  }
  column "created_at" {
    type    = timestamptz
    default = sql("now()")
  }

  primary_key {
    columns = [column.id]
  }

  index "job_diagnostics_job_id_node_id_id_idx" {
    columns = [column.job_id, column.node_id, column.id]
  }
  index "job_diagnostics_created_at_idx" {
    columns = [column.created_at]
  }
}

table "job_complete_events" {
  schema   = schema.public
  unlogged = true

  column "job_id" {
    type = text
  }
  column "data" {
    type = json
  }
  column "created_at" {
    type    = timestamptz
    default = sql("now()")
  }

  primary_key {
    columns = [column.job_id]
  }

  index "job_complete_events_created_at_idx" {
    columns = [column.created_at]
  }
}

// Intermediate-data view renders in progress, one row per view, shared by every API instance.
// A row is deleted when its render ends; one left by a stopped server is replaced once it expires.
table "view_render_claims" {
  schema = schema.public

  column "job_id" {
    type = text
  }
  column "file_id" {
    type = text
  }
  column "view_key" {
    type = text
  }
  column "holder" {
    type    = text
    comment = "random per render; only the holder releases the claim"
  }
  column "started_at" {
    type = timestamptz
  }
  column "expires_at" {
    type = timestamptz
  }

  primary_key {
    columns = [column.job_id, column.file_id, column.view_key]
  }
}

// When the periodic sweep last reconciled each job; a job it never reconciled has no row.
table "job_sweeps" {
  schema = schema.public

  column "job_id" {
    type = text
  }
  column "swept_at" {
    type = timestamptz
  }

  primary_key {
    columns = [column.job_id]
  }
}
