import { renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import * as Y from "yjs";

import { DEFAULT_ENTRY_GRAPH_ID } from "@flow/global-constants";
import {
  yEdgeConstructor,
  yWorkflowConstructor,
} from "@flow/lib/yjs/conversions";
import type { YWorkflow } from "@flow/lib/yjs/types";
import type { EngineReadyWorkflow, Node } from "@flow/types";
import { createEngineReadyWorkflow } from "@flow/utils/toEngineWorkflow/engineReadyWorkflow";

import useGraphStaleness from "./useGraphStaleness";

type JobEntry = Record<string, any>;

const state = vi.hoisted(() => ({
  job: undefined as JobEntry | undefined,
  ownJobId: undefined as string | undefined,
  // undefined while loading, null when the server has no workflow for the run.
  workflow: undefined as EngineReadyWorkflow | null | undefined,
}));
const updateDebugJob = vi.hoisted(() =>
  vi.fn(async (fn: (prev: JobEntry | undefined) => JobEntry | undefined) => {
    state.job = fn(state.job);
  }),
);

vi.mock("@flow/lib/indexedDB", () => ({
  useDebugRunJob: () => ({ debugJob: state.job, loaded: true, updateDebugJob }),
  useDebugRuns: () => ({
    ownRun: state.ownJobId ? { jobId: state.ownJobId } : undefined,
  }),
}));

vi.mock("@flow/lib/gql/job", () => ({
  useJob: () => ({
    useGetJobWorkflow: (_jobId: string, enabled: boolean) => ({
      workflow: enabled ? state.workflow : undefined,
      isError: false,
    }),
  }),
}));

vi.mock("@flow/stores", () => ({
  useCurrentProject: () => [{ id: "project-1" }],
}));

const buildGraph = () => {
  const doc = new Y.Doc();
  const yWorkflows = doc.getMap<YWorkflow>("workflows");
  doc.transact(() => {
    const yWorkflow = new Y.Map() as YWorkflow;
    const yNodes = new Y.Map<any>();
    const yNode = new Y.Map<any>();
    const yData = new Y.Map<any>();
    yData.set("params", { value: 1 });
    yNode.set("data", yData);
    yNodes.set("node-1", yNode);
    yWorkflow.set("nodes", yNodes);
    yWorkflow.set("edges", new Y.Map<any>());
    yWorkflows.set("workflow-1", yWorkflow);
  });
  const yData = (yWorkflows.get("workflow-1")?.get("nodes") as Y.Map<any>)
    .get("node-1")
    .get("data") as Y.Map<any>;
  return { yWorkflows, yData };
};

describe("useGraphStaleness", () => {
  beforeEach(() => {
    updateDebugJob.mockClear();
    state.workflow = undefined;
  });

  test("marks a node edited during a run as stale", () => {
    const { yWorkflows, yData } = buildGraph();
    state.job = { projectId: "project-1", jobId: "job-1", status: "running" };
    state.ownJobId = "job-1";

    const { rerender } = renderHook(() =>
      useGraphStaleness({ yWorkflows, undoManager: null }),
    );
    expect(state.job?.graphSnapshot).toBeDefined();
    rerender();

    yData.set("params", { value: 2 });

    expect(state.job?.isRunStale).toBe(true);
    expect(state.job?.staleNodeIds).toEqual(["node-1"]);
  });

  describe("edge changes", () => {
    // A → B → C, with an edge X → B that the run also had.
    const chain = (): Node[] =>
      ["A", "B", "C", "X"].map((id) => ({
        id,
        type: "transformer",
        position: { x: 0, y: 0 },
        data: { officialName: `Action${id}`, params: { value: 1 } },
      }));
    const chainEdges = [
      { id: "A-B", source: "A", target: "B" },
      { id: "B-C", source: "B", target: "C" },
      { id: "X-B", source: "X", target: "B" },
    ];

    const setup = () => {
      const doc = new Y.Doc();
      const yWorkflows = doc.getMap<YWorkflow>("workflows");
      yWorkflows.set(
        DEFAULT_ENTRY_GRAPH_ID,
        yWorkflowConstructor(
          DEFAULT_ENTRY_GRAPH_ID,
          "Main",
          chain(),
          chainEdges,
        ),
      );
      state.job = { projectId: "project-1", jobId: "job-1", status: "done" };
      state.ownJobId = "job-1";
      const { rerender } = renderHook(() =>
        useGraphStaleness({ yWorkflows, undoManager: null }),
      );
      rerender();
      const yEdges = yWorkflows
        .get(DEFAULT_ENTRY_GRAPH_ID)
        ?.get("edges") as Y.Map<any>;
      return { doc, yWorkflows, yEdges };
    };

    test("marks the target and its descendants when an edge is deleted", () => {
      const { yEdges } = setup();

      yEdges.delete("X-B");

      expect(state.job?.isRunStale).toBe(true);
      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["B", "C"]);
    });

    test("marks the target when another user deletes an edge", () => {
      const { doc, yEdges } = setup();
      const peer = new Y.Doc();
      Y.applyUpdate(peer, Y.encodeStateAsUpdate(doc));
      peer.on("update", (u: Uint8Array) => Y.applyUpdate(doc, u, "remote"));

      const peerEdges = peer
        .getMap<YWorkflow>("workflows")
        .get(DEFAULT_ENTRY_GRAPH_ID)
        ?.get("edges") as Y.Map<any>;
      peerEdges.delete("X-B");

      expect(yEdges.has("X-B")).toBe(false);
      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["B", "C"]);
    });

    test("marks the old target when an edge is replaced", () => {
      const { yEdges } = setup();

      yEdges.set(
        "X-B",
        yEdgeConstructor({ id: "X-B", source: "X", target: "C" }),
      );

      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["B", "C"]);
    });

    test("marks the target of an edge added after the run and then deleted", () => {
      const { yEdges } = setup();

      yEdges.set(
        "X-C",
        yEdgeConstructor({ id: "X-C", source: "X", target: "C" }),
      );
      yEdges.delete("X-C");

      // The graph matches the run again.
      expect(state.job?.isRunStale).toBe(false);
    });
  });

  describe("a run started elsewhere", () => {
    const action = (id: string, value: number): Node => ({
      id,
      type: "transformer",
      position: { x: 0, y: 0 },
      data: { officialName: `Action${id}`, params: { value } },
    });
    const nodes = (aValue: number) => [action("A", aValue), action("B", 1)];
    const edges = [{ id: "A-B", source: "A", target: "B" }];

    // The canvas now, and the workflow the run sent when A's value was 1.
    const setup = (aValueNow: number) => {
      const doc = new Y.Doc();
      const yWorkflows = doc.getMap<YWorkflow>("workflows");
      yWorkflows.set(
        DEFAULT_ENTRY_GRAPH_ID,
        yWorkflowConstructor(
          DEFAULT_ENTRY_GRAPH_ID,
          "Main",
          nodes(aValueNow),
          edges,
        ),
      );
      const run = createEngineReadyWorkflow(
        "Project",
        [],
        [{ id: DEFAULT_ENTRY_GRAPH_ID, name: "Main", nodes: nodes(1), edges }],
      );
      state.job = { projectId: "project-1", jobId: "job-2" };
      state.ownJobId = "job-1";
      return { yWorkflows, run };
    };

    test("waits for the run's workflow, then marks what changed since the run", () => {
      const { yWorkflows, run } = setup(2);

      const { rerender } = renderHook(() =>
        useGraphStaleness({ yWorkflows, undoManager: null }),
      );
      expect(state.job?.graphSnapshot).toBeUndefined();

      state.workflow = run;
      rerender();

      expect(state.job?.baseline).toBe("run");
      expect(state.job?.isRunStale).toBe(true);
      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["A", "B"]);
    });

    test("marks the target when another user deletes an edge the run had", () => {
      const { yWorkflows, run } = setup(1);
      state.workflow = run;
      const { rerender } = renderHook(() =>
        useGraphStaleness({ yWorkflows, undoManager: null }),
      );
      rerender();
      expect(state.job?.isRunStale).toBe(false);

      const doc = yWorkflows.doc as Y.Doc;
      const peer = new Y.Doc();
      Y.applyUpdate(peer, Y.encodeStateAsUpdate(doc));
      peer.on("update", (u: Uint8Array) => Y.applyUpdate(doc, u, "remote"));
      (
        peer
          .getMap<YWorkflow>("workflows")
          .get(DEFAULT_ENTRY_GRAPH_ID)
          ?.get("edges") as Y.Map<any>
      ).delete("A-B");

      expect(state.job?.isRunStale).toBe(true);
      expect(state.job?.staleNodeIds).toEqual(["B"]);
    });

    test("marks nothing when the canvas matches the run", () => {
      const { yWorkflows, run } = setup(1);
      state.workflow = run;

      renderHook(() => useGraphStaleness({ yWorkflows, undoManager: null }));

      expect(state.job?.baseline).toBe("run");
      expect(state.job?.isRunStale).toBe(false);
    });

    test("measures a run opened before from its workflow, not its old snapshot", () => {
      const { yWorkflows, run } = setup(2);
      // What an earlier version stored: the canvas when the run was opened.
      state.job = {
        ...state.job,
        graphSnapshot: {
          nodeHashes: {},
          nodeIds: {},
          edgeSignatures: {},
          subworkflowBridges: [],
        },
        isRunStale: false,
        staleNodeIds: [],
      };
      state.workflow = run;

      renderHook(() => useGraphStaleness({ yWorkflows, undoManager: null }));

      expect(state.job?.baseline).toBe("run");
      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["A", "B"]);
    });

    test("keeps edits made while the workflow loaded when the run has none", () => {
      const { yWorkflows } = setup(1);

      const { rerender } = renderHook(() =>
        useGraphStaleness({ yWorkflows, undoManager: null }),
      );
      const yNodes = yWorkflows
        .get(DEFAULT_ENTRY_GRAPH_ID)
        ?.get("nodes") as Y.Map<any>;
      (yNodes.get("A").get("data") as Y.Map<any>).set("params", { value: 5 });
      state.workflow = null;
      rerender();

      expect(state.job?.baseline).toBe("unavailable");
      expect([...(state.job?.staleNodeIds ?? [])].sort()).toEqual(["A", "B"]);
    });

    test("falls back to the canvas at opening when the run has no workflow", () => {
      const { yWorkflows } = setup(2);
      state.workflow = null;

      renderHook(() => useGraphStaleness({ yWorkflows, undoManager: null }));

      expect(state.job?.baseline).toBe("unavailable");
      expect(state.job?.isRunStale).toBe(false);
      expect(state.job?.graphSnapshot).toBeDefined();
    });
  });
});
