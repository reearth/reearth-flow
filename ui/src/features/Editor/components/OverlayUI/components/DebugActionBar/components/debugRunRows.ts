import type { JobState } from "@flow/stores";
import type { AwarenessUser, Job, JobStatus } from "@flow/types";

export type DebugRunRunner = {
  name: string;
  photoURL?: string;
  color?: string;
};

export type DebugRunRow = {
  jobId: string;
  // Unset when the run is the user's own, or nobody is known to have started it.
  runner?: DebugRunRunner;
  // Started by the user, here or in another browser.
  byMe: boolean;
  // The run this browser last started.
  isOwn: boolean;
  isShown: boolean;
  status?: JobStatus;
  startedAt?: number;
  // Who started it, so each person's latest run can stand for them. Unset for
  // a run known only from this browser.
  who?: string;
};

type Sources = {
  ownRun?: JobState;
  otherRuns: JobState[];
  shownJobId?: string;
  // Collaborators in the editor now, with the run each is showing as theirs.
  liveRuns: AwarenessUser[];
  recentRuns: Job[];
  meId?: string;
  runBy: (job: Pick<Job, "runById">) => DebugRunRunner | undefined;
};

// Each person's latest debug run on the project, plus the run the canvas shows:
// the user's own first, then the rest newest first, each with the freshest
// status any source has for it.
export function toDebugRunRows({
  ownRun,
  otherRuns,
  shownJobId,
  liveRuns,
  recentRuns,
  meId,
  runBy,
}: Sources): DebugRunRow[] {
  const rows = new Map<string, DebugRunRow>();
  const row = (jobId: string): DebugRunRow => {
    let r = rows.get(jobId);
    if (!r) {
      r = {
        jobId,
        byMe: false,
        isOwn: false,
        isShown: jobId === shownJobId,
      };
      rows.set(jobId, r);
    }
    return r;
  };

  // From least to most current, so later sources win.
  for (const run of otherRuns) {
    const r = row(run.jobId);
    r.status = run.status;
    if (run.joinedUserName) r.runner = { name: run.joinedUserName };
  }

  for (const job of recentRuns) {
    const r = row(job.id);
    r.status = job.status;
    r.startedAt = Date.parse(job.startedAt) || undefined;
    if (meId && job.runById === meId) {
      r.byMe = true;
      r.runner = undefined;
      r.who = "me";
    } else {
      r.runner = runBy(job) ?? r.runner;
      r.who = job.runById ? `id:${job.runById}` : "unknown";
    }
  }

  for (const user of liveRuns) {
    const run = user.debugRun;
    if (!run?.jobId) continue;
    const r = row(run.jobId);
    r.status = run.status ?? r.status;
    r.startedAt ??= run.startedAt;
    if (!r.byMe) {
      r.runner = {
        name: user.userName,
        photoURL: user.photoURL ?? r.runner?.photoURL,
        color: user.color,
      };
    }
    // Awareness carries no user ID, so a run the server has not listed yet is
    // matched to its runner's listed runs by name.
    r.who ??=
      [...rows.values()].find(
        (other) =>
          other.who?.startsWith("id:") && other.runner?.name === user.userName,
      )?.who ?? `name:${user.userName}`;
  }

  if (ownRun) {
    const r = row(ownRun.jobId);
    r.isOwn = true;
    r.byMe = true;
    r.runner = undefined;
    r.status = ownRun.status ?? r.status;
    r.who = "me";
  }

  const newestFirst = [...rows.values()].sort(
    (a, b) => (b.startedAt ?? 0) - (a.startedAt ?? 0),
  );
  // The user's own run stands for them even when they ran later elsewhere.
  const seen = new Set<string>(ownRun ? ["me"] : []);
  const kept = newestFirst.filter((r) => {
    if (r.isOwn) return true;
    if (r.who && !seen.has(r.who)) {
      seen.add(r.who);
      return true;
    }
    return r.isShown;
  });
  return kept.sort((a, b) => (a.isOwn === b.isOwn ? 0 : a.isOwn ? -1 : 1));
}
