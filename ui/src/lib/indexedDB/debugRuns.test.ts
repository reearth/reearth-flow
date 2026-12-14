import { describe, expect, test } from "vitest";

import { MAX_OTHER_RUNS } from "@flow/stores";
import type { DebugRunsState, JobState } from "@flow/stores";

import {
  activeRun,
  openRun,
  setOwnRun,
  showRun,
  updateActiveRun,
  updateRunById,
} from "./debugRuns";

const run = (jobId: string, extra: Partial<JobState> = {}): JobState => ({
  projectId: "p",
  jobId,
  status: "completed",
  ...extra,
});

describe("debug runs record", () => {
  test("opening another run keeps the user's own and shows the other", () => {
    const mine = run("mine", { variables: [] });
    const state = openRun(setOwnRun(undefined, mine), run("theirs"));

    expect(state?.own).toBe(mine);
    expect(activeRun(state)?.jobId).toBe("theirs");
    expect(activeRun(showRun(state, undefined))).toBe(mine);
  });

  test("reopening a run keeps what was selected on it and moves it to the front", () => {
    const selected = run("a", {
      joinedUserName: "Aiko",
      focusedIntermediateData: "url",
    });
    let state: DebugRunsState | undefined = {
      others: [run("b"), selected],
    };

    state = openRun(state, run("a", { status: "failed" }));

    expect(state?.others.map((r) => r.jobId)).toEqual(["a", "b"]);
    expect(state?.others[0]).toMatchObject({
      focusedIntermediateData: "url",
      joinedUserName: "Aiko",
      status: "failed",
    });
  });

  test("keeps at most MAX_OTHER_RUNS others, dropping the least recently opened", () => {
    let state: DebugRunsState | undefined;
    for (let i = 0; i <= MAX_OTHER_RUNS; i++) {
      state = openRun(state, run(`r${i}`));
    }

    expect(state?.others).toHaveLength(MAX_OTHER_RUNS);
    expect(state?.others.some((r) => r.jobId === "r0")).toBe(false);
  });

  test("opening the user's own run shows it rather than copying it", () => {
    const state = openRun(
      openRun(setOwnRun(undefined, run("mine")), run("theirs")),
      run("mine"),
    );

    expect(state?.others.map((r) => r.jobId)).toEqual(["theirs"]);
    expect(state?.activeJobId).toBeUndefined();
  });

  test("starting a run shows it, and drops it from the others if it was there", () => {
    const state = setOwnRun(
      { others: [run("next"), run("theirs")], activeJobId: "theirs" },
      run("next"),
    );

    expect(state).toEqual({
      own: run("next"),
      others: [run("theirs")],
      activeJobId: undefined,
    });
  });

  test("updates only the shown run", () => {
    const state = openRun(setOwnRun(undefined, run("mine")), run("theirs"));

    const next = updateActiveRun(state, (prev) =>
      prev ? { ...prev, focusedIntermediateData: "url" } : prev,
    );

    expect(next?.own).toEqual(run("mine"));
    expect(next?.others[0].focusedIntermediateData).toBe("url");
  });

  test("closing the shown run falls back to the user's own", () => {
    const state = openRun(setOwnRun(undefined, run("mine")), run("theirs"));

    const next = updateActiveRun(state, () => undefined);

    expect(next).toEqual({
      own: run("mine"),
      others: [],
      activeJobId: undefined,
    });
  });

  test("clears the record once no runs are left", () => {
    expect(
      updateActiveRun(setOwnRun(undefined, run("mine")), () => undefined),
    ).toBeUndefined();
  });

  test("returns the same record when nothing changes", () => {
    const state = setOwnRun(undefined, run("mine"));

    expect(updateActiveRun(state, (prev) => prev)).toBe(state);
    expect(showRun(state, undefined)).toBe(state);
    expect(updateRunById(state, "missing", (r) => r)).toBe(state);
  });

  test("updates a run by id whether or not it is shown", () => {
    const state = openRun(
      setOwnRun(undefined, run("mine", { status: "running" })),
      run("theirs"),
    );

    const next = updateRunById(state, "mine", (r) => ({
      ...r,
      status: "completed",
    }));

    expect(next?.own?.status).toBe("completed");
    expect(activeRun(next)?.jobId).toBe("theirs");
  });

  test("showing a run that is not kept shows the user's own", () => {
    const state = setOwnRun(undefined, run("mine"));

    expect(activeRun(showRun(state, "gone"))?.jobId).toBe("mine");
  });
});
