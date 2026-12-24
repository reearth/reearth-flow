-- Create index "jobs_reconcile_due_idx" to table: "jobs"
CREATE INDEX "jobs_reconcile_due_idx" ON "jobs" ("started_at") WHERE ((status <> ALL (ARRAY['COMPLETED'::text, 'FAILED'::text, 'CANCELLED'::text])) OR artifacts_pending OR ((notification_url IS NOT NULL) AND (notified_at IS NULL)));
-- Create "job_sweeps" table
CREATE TABLE "job_sweeps" (
  "job_id" text NOT NULL,
  "swept_at" timestamptz NOT NULL,
  PRIMARY KEY ("job_id")
);
