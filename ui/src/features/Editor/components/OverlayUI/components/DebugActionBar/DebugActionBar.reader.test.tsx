import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";

import { EditorProvider } from "@flow/features/Editor/editorContext";
import type { EditorContextType } from "@flow/features/Editor/editorContext";
import type * as PermissionsModule from "@flow/lib/permissions";
import { Role } from "@flow/types";
import type { AwarenessUser } from "@flow/types";

import DebugActionBar from "./index";

// A reader may open other people's debug runs to watch them, but must never
// drive one. Stopping matters as much as starting: stop acts on the run the
// canvas shows, so an ungated stop button would cancel THEIR run.

const roleState = vi.hoisted(() => ({ role: "writer" as Role }));

vi.mock("@flow/lib/permissions", async (importOriginal) => {
  const actual = await importOriginal<typeof PermissionsModule>();
  return {
    ...actual,
    usePermissions: () => actual.permissionsFor(roleState.role),
  };
});

const state = {
  jobStatus: undefined as string | undefined,
  jobs: [] as { projectId: string; jobId: string; status?: string }[],
};

vi.mock("@flow/stores", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  useCurrentProject: () => [{ id: "p1" }, vi.fn()],
}));

vi.mock("@flow/lib/indexedDB", () => ({
  useDebugRunJob: (projectId?: string) => ({
    debugJob: state.jobs.find((job) => job.projectId === projectId),
    loaded: true,
    updateDebugJob: vi.fn(),
  }),
  useDebugRuns: (projectId?: string) => {
    const own = state.jobs.find((job) => job.projectId === projectId);
    return { ownRun: own, otherRuns: [], activeJobId: own?.jobId };
  },
}));

vi.mock("@flow/lib/gql", () => ({
  useUser: () => ({ useGetMe: () => ({ me: undefined }) }),
}));

vi.mock("@flow/lib/gql/subscriptions/useSubscription", () => ({
  useSubscription: () => ({ data: state.jobStatus }),
}));

vi.mock("@flow/lib/gql/job", () => ({
  useJob: () => ({
    useGetRecentDebugRuns: () => ({ recentDebugRuns: [], refetch: vi.fn() }),
    useGetJob: () => ({
      job: state.jobs[0]
        ? { id: state.jobs[0].jobId, status: state.jobs[0].status }
        : undefined,
      refetch: vi.fn(),
    }),
  }),
}));

vi.mock("@xyflow/react", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  useReactFlow: () => ({ getNodes: () => [] }),
}));

const activeUsersDebugRuns = [
  {
    clientId: 7,
    userName: "Someone Else",
    color: "#fff",
    debugRun: { jobId: "j-other", startedAt: Date.now() },
  },
] as unknown as AwarenessUser[];

const renderBar = (role: Role) => {
  roleState.role = role;
  return render(
    <EditorProvider
      value={
        {
          isLocked: false,
          isReaderRestricted: role === Role.Reader,
          canViewIntermediateData: false,
        } as EditorContextType
      }>
      <DebugActionBar
        activeUsersDebugRuns={activeUsersDebugRuns}
        selectedNodeIds={[]}
        edges={[]}
        isSaving={false}
        onDebugRunOpen={vi.fn()}
        onDebugRunStart={vi.fn()}
        onDebugRunStop={vi.fn()}
        onResetDebugRunWorkflowVariables={vi.fn()}
        refetchWorkflowVariables={vi.fn()}
      />
    </EditorProvider>,
  );
};

// The bar is all icon buttons with no text, so its controls are addressed by
// position. Popover triggers add role="button" wrapper divs; dropping those
// leaves the real controls in render order:
//   0 start, 1 run-menu caret, 2 stop, 3 clear, 4 debug runs list.
const controls = () =>
  screen.getAllByRole("button").filter((el) => el.tagName === "BUTTON");
const startButton = () => controls()[0];
const stopButton = () => controls()[2];
const runsButton = () => controls()[4];

describe("DebugActionBar reader restrictions", () => {
  beforeEach(() => {
    state.jobStatus = undefined;
    state.jobs = [];
  });

  test("a reader cannot start a run, but can still open one", () => {
    renderBar(Role.Reader);

    expect(startButton()).toBeDisabled();
    // Opening is a read: it stays available so a reader can watch a run.
    expect(runsButton()).toBeEnabled();
  });

  test("a writer can start a run under the same conditions", () => {
    renderBar(Role.Writer);

    // Same state, only the role differs — so the role is what disables start.
    expect(startButton()).toBeEnabled();
  });

  test("a reader cannot stop a run they opened", () => {
    state.jobStatus = "running";
    state.jobs = [{ projectId: "p1", jobId: "j-other", status: "running" }];

    renderBar(Role.Reader);

    expect(stopButton()).toBeDisabled();
  });

  test("a writer can stop a running job", () => {
    state.jobStatus = "running";
    state.jobs = [{ projectId: "p1", jobId: "j-mine", status: "running" }];

    renderBar(Role.Writer);

    expect(stopButton()).toBeEnabled();
  });
});
