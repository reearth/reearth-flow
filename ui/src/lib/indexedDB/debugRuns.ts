import type { DebugRunsState, JobState } from "@flow/stores";
import { MAX_OTHER_RUNS } from "@flow/stores";

// Transitions of a project's debug runs record. Each returns `prev` when
// nothing changes, and `undefined` when no runs are left to keep.

const tidy = (
  prev: DebugRunsState | undefined,
  next: DebugRunsState,
): DebugRunsState | undefined => {
  if (!next.own && next.others.length === 0) return undefined;
  const activeJobId =
    next.activeJobId &&
    next.activeJobId !== next.own?.jobId &&
    next.others.some((run) => run.jobId === next.activeJobId)
      ? next.activeJobId
      : undefined;
  const tidied = { ...next, activeJobId };
  return prev &&
    prev.own === tidied.own &&
    prev.activeJobId === tidied.activeJobId &&
    prev.others.length === tidied.others.length &&
    prev.others.every((run, i) => run === tidied.others[i])
    ? prev
    : tidied;
};

export function activeRun(
  state: DebugRunsState | undefined,
): JobState | undefined {
  if (!state) return undefined;
  return (
    (state.activeJobId &&
      state.others.find((run) => run.jobId === state.activeJobId)) ||
    state.own
  );
}

// Applies `update` to the run the canvas shows. Returning `undefined` closes it.
export function updateActiveRun(
  state: DebugRunsState | undefined,
  update: (prev: JobState | undefined) => JobState | undefined,
): DebugRunsState | undefined {
  const current = activeRun(state);
  const next = update(current);
  if (next === current) return state;

  const others = state?.others ?? [];
  if (current && current !== state?.own) {
    return tidy(state, {
      ...state,
      others: next
        ? others.map((run) => (run === current ? next : run))
        : others.filter((run) => run !== current),
    });
  }
  return tidy(state, { ...state, others, own: next });
}

// Makes `job` the user's own run and shows it.
export function setOwnRun(
  state: DebugRunsState | undefined,
  job: JobState,
): DebugRunsState | undefined {
  return tidy(state, {
    own: job,
    others: (state?.others ?? []).filter((run) => run.jobId !== job.jobId),
    activeJobId: undefined,
  });
}

// Shows `job`, keeping what this browser already holds for it, such as the
// intermediate data selected on it.
export function openRun(
  state: DebugRunsState | undefined,
  job: JobState,
): DebugRunsState | undefined {
  if (state?.own?.jobId === job.jobId) {
    return tidy(state, { ...state, activeJobId: undefined });
  }
  const others = state?.others ?? [];
  const kept = others.find((run) => run.jobId === job.jobId);
  const opened = kept
    ? {
        ...kept,
        status: job.status ?? kept.status,
        joinedUserName: job.joinedUserName ?? kept.joinedUserName,
      }
    : job;
  return tidy(state, {
    ...state,
    others: [opened, ...others.filter((run) => run.jobId !== job.jobId)].slice(
      0,
      MAX_OTHER_RUNS,
    ),
    activeJobId: job.jobId,
  });
}

// Shows the run with `jobId`, or the user's own run when it is unset.
export function showRun(
  state: DebugRunsState | undefined,
  jobId: string | undefined,
): DebugRunsState | undefined {
  if (!state) return state;
  return tidy(state, { ...state, activeJobId: jobId });
}

// Applies `update` to the kept run with `jobId`, whether or not it is shown.
export function updateRunById(
  state: DebugRunsState | undefined,
  jobId: string,
  update: (prev: JobState) => JobState,
): DebugRunsState | undefined {
  if (!state) return state;
  const own = state.own?.jobId === jobId ? update(state.own) : state.own;
  const others = state.others.map((run) =>
    run.jobId === jobId ? update(run) : run,
  );
  return tidy(state, { ...state, own, others });
}
