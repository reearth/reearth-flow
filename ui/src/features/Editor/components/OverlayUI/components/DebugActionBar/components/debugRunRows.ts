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

// Every debug run worth offering for the project: the user's own first, then
// the rest newest first, each with the freshest status any source has for it.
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
    } else {
      r.runner = runBy(job) ?? r.runner;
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
  }

  if (ownRun) {
    const r = row(ownRun.jobId);
    r.isOwn = true;
    r.byMe = true;
    r.runner = undefined;
    r.status = ownRun.status ?? r.status;
  }

  return [...rows.values()].sort((a, b) => {
    if (a.isOwn !== b.isOwn) return a.isOwn ? -1 : 1;
    return (b.startedAt ?? 0) - (a.startedAt ?? 0);
  });
}
