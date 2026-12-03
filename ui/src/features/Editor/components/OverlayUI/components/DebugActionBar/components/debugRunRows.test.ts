import { describe, expect, test } from "vitest";

import type { AwarenessUser, Job, JobStatus } from "@flow/types";

import { toDebugRunRows } from "./debugRunRows";

const job = (id: string, startedAt: string, runById?: string): Job => ({
  id,
  workspaceId: "ws",
  status: "completed",
  startedAt,
  completedAt: "",
  runById,
});

const live = (
  jobId: string,
  userName: string,
  status: JobStatus,
): AwarenessUser => ({
  clientId: 1,
  color: "#f00",
  userName,
  debugRun: { projectId: "p", jobId, startedAt: 0, status },
});

const runBy = (j: Pick<Job, "runById">) =>
  j.runById ? { name: `member ${j.runById}` } : undefined;

describe("toDebugRunRows", () => {
  test("puts the user's own run first, then the rest newest first", () => {
    const rows = toDebugRunRows({
      ownRun: { projectId: "p", jobId: "own", status: "running" },
      otherRuns: [],
      liveRuns: [],
      recentRuns: [
        job("older", "2026-12-03T09:00:00Z", "u2"),
        job("own", "2026-12-03T08:00:00Z", "me"),
        job("newer", "2026-12-03T10:00:00Z", "u3"),
      ],
      meId: "me",
      runBy,
    });

    expect(rows.map((r) => r.jobId)).toEqual(["own", "newer", "older"]);
    expect(rows[0]).toMatchObject({
      isOwn: true,
      byMe: true,
      status: "running",
    });
    expect(rows[1].runner).toEqual({ name: "member u3" });
  });

  test("marks the user's runs from elsewhere as theirs without making them own", () => {
    const [row] = toDebugRunRows({
      otherRuns: [],
      liveRuns: [],
      recentRuns: [job("elsewhere", "2026-12-03T09:00:00Z", "me")],
      meId: "me",
      runBy,
    });

    expect(row).toMatchObject({ byMe: true, isOwn: false, runner: undefined });
  });

  test("prefers a collaborator's live status and presence over the server's", () => {
    const [row] = toDebugRunRows({
      otherRuns: [],
      liveRuns: [live("j", "Aiko", "running")],
      recentRuns: [job("j", "2026-12-03T09:00:00Z", "u2")],
      meId: "me",
      runBy,
    });

    expect(row.status).toBe("running");
    expect(row.runner).toEqual({
      name: "Aiko",
      color: "#f00",
      photoURL: undefined,
    });
    expect(row.startedAt).toBe(Date.parse("2026-12-03T09:00:00Z"));
  });

  test("keeps runs opened here that the server no longer lists", () => {
    const rows = toDebugRunRows({
      otherRuns: [
        {
          projectId: "p",
          jobId: "old",
          status: "completed",
          joinedUserName: "Ben",
        },
      ],
      shownJobId: "old",
      liveRuns: [],
      recentRuns: [],
      runBy,
    });

    expect(rows).toEqual([
      {
        jobId: "old",
        byMe: false,
        isOwn: false,
        isShown: true,
        status: "completed",
        runner: { name: "Ben" },
      },
    ]);
  });
});
