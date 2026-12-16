-- Modify "jobs" table
ALTER TABLE "jobs" ADD COLUMN "swept_at" timestamptz NULL;
-- Create index "jobs_reconcile_due_idx" to table: "jobs"
CREATE INDEX "jobs_reconcile_due_idx" ON "jobs" ("swept_at" NULLS FIRST, "started_at") WHERE ((status <> ALL (ARRAY['COMPLETED'::text, 'FAILED'::text, 'CANCELLED'::text])) OR artifacts_pending OR ((notification_url IS NOT NULL) AND (notified_at IS NULL)));
