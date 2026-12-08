-- Create index "job_logs_job_id_id_idx" to table: "job_logs"
CREATE INDEX "job_logs_job_id_id_idx" ON "job_logs" ("job_id", "id");
-- Create index "job_user_facing_logs_job_id_id_idx" to table: "job_user_facing_logs"
CREATE INDEX "job_user_facing_logs_job_id_id_idx" ON "job_user_facing_logs" ("job_id", "id");
