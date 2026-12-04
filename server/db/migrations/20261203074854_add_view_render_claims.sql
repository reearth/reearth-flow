-- Create "view_render_claims" table
CREATE TABLE "view_render_claims" (
  "job_id" text NOT NULL,
  "file_id" text NOT NULL,
  "view_key" text NOT NULL,
  "holder" text NOT NULL,
  "started_at" timestamptz NOT NULL,
  "expires_at" timestamptz NOT NULL,
  PRIMARY KEY ("job_id", "file_id", "view_key")
);
-- Set comment to column: "holder" on table: "view_render_claims"
COMMENT ON COLUMN "view_render_claims"."holder" IS 'random per render; only the holder releases the claim';
