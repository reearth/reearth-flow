import type { JobStatus } from "@flow/types";

// The colour, and animation for a live run, of a debug run's status dot.
export const statusDotClass = (status?: JobStatus) =>
  status === "completed"
    ? "bg-success"
    : status === "running"
      ? "active-node-status"
      : status === "cancelled"
        ? "bg-warning"
        : status === "failed"
          ? "bg-destructive"
          : status === "queued"
            ? "queued-node-status"
            : "bg-secondary";
