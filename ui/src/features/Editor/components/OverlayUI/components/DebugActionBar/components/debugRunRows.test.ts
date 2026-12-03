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
  startedAt = 0,
): AwarenessUser => ({
  clientId: 1,
  color: "#f00",
  userName,
  debugRun: { projectId: "p", jobId, startedAt, status },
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
  test("lists only each person's latest run", () => {
    const rows = toDebugRunRows({
      ownRun: { projectId: "p", jobId: "own", status: "completed" },
      otherRuns: [],
      liveRuns: [],
      recentRuns: [
        job("u2-new", "2026-12-03T10:00:00Z", "u2"),
        job("mine-elsewhere", "2026-12-03T09:30:00Z", "me"),
        job("u2-old", "2026-12-03T09:00:00Z", "u2"),
      ],
      meId: "me",
      runBy,
    });

    // The user's own run stands for them, so their run from elsewhere goes too.
    expect(rows.map((r) => r.jobId)).toEqual(["own", "u2-new"]);
  });

  test("keeps the shown run even when its runner has run since", () => {
    const rows = toDebugRunRows({
      otherRuns: [{ projectId: "p", jobId: "u2-old", joinedUserName: "Ben" }],
      shownJobId: "u2-old",
      liveRuns: [],
      recentRuns: [
        job("u2-new", "2026-12-03T10:00:00Z", "u2"),
        job("u2-old", "2026-12-03T09:00:00Z", "u2"),
      ],
      meId: "me",
      runBy,
    });

    expect(rows.map((r) => [r.jobId, r.isShown])).toEqual([
      ["u2-new", false],
      ["u2-old", true],
    ]);
  });

  test("lets a collaborator's new live run replace their listed one", () => {
    const rows = toDebugRunRows({
      otherRuns: [],
      liveRuns: [
        live(
          "u2-live",
          "member u2",
          "running",
          Date.parse("2026-12-03T11:00:00Z"),
        ),
      ],
      recentRuns: [job("u2-old", "2026-12-03T09:00:00Z", "u2")],
      meId: "me",
      runBy,
    });

    expect(rows.map((r) => r.jobId)).toEqual(["u2-live"]);
  });

  test("drops runs opened here that are neither shown nor anyone's latest", () => {
    const rows = toDebugRunRows({
      otherRuns: [{ projectId: "p", jobId: "gone", joinedUserName: "Ben" }],
      liveRuns: [],
      recentRuns: [],
      runBy,
    });

    expect(rows).toEqual([]);
  });
});
