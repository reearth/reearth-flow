import { describe, expect, test } from "vitest";
import * as Y from "yjs";

import { DEFAULT_ENTRY_GRAPH_ID } from "@flow/global-constants";
import {
  rebuildWorkflow,
  yWorkflowConstructor,
} from "@flow/lib/yjs/conversions";
import type { YWorkflow } from "@flow/lib/yjs/types";
import type { Edge, Node, NodeType, Workflow } from "@flow/types";
import { createEngineReadyWorkflow } from "@flow/utils/toEngineWorkflow/engineReadyWorkflow";
import { trimWorkflowsToNode } from "@flow/utils/toEngineWorkflow/trimToNode";

import { runBaseline } from "./runBaseline";
import {
  captureSnapshot,
  computeStaleNodesFromDiff,
  isSnapshotDifferent,
} from "./useGraphStaleness";

const node = (
  id: string,
  params: Record<string, unknown> = {},
  extra: Partial<Node["data"]> = {},
  type: NodeType = "transformer",
): Node => ({
  id,
  type,
  position: { x: 0, y: 0 },
  data: { officialName: `Action${id}`, params, ...extra },
});

const edge = (source: string, target: string): Edge => ({
  id: `${source}-${target}`,
  source,
  target,
});

const main = (nodes: Node[], edges: Edge[]): Workflow => ({
  id: DEFAULT_ENTRY_GRAPH_ID,
  name: "Main",
  nodes,
  edges,
});

// A → B → C
const chain = () =>
  main(
    [node("A", { value: 1 }), node("B"), node("C")],
    [edge("A", "B"), edge("B", "C")],
  );

const toYWorkflows = (workflows: Workflow[]) => {
  const doc = new Y.Doc();
  const yWorkflows = doc.getMap<YWorkflow>("workflows");
  doc.transact(() => {
    for (const wf of workflows) {
      yWorkflows.set(
        wf.id,
        yWorkflowConstructor(wf.id, wf.name ?? wf.id, wf.nodes, wf.edges),
      );
    }
  });
  return yWorkflows;
};

// The actions on the canvas marked out of date for a run of `atRun` once the
// canvas is `now`, or undefined when the canvas still matches the run.
const staleSince = (
  atRun: Workflow[],
  now: Workflow[],
  { endNodeId }: { endNodeId?: string } = {},
) => {
  const ran = endNodeId
    ? trimWorkflowsToNode(atRun, endNodeId)?.workflows
    : atRun;
  const run = createEngineReadyWorkflow("Project", [], ran);
  if (!run) throw new Error("no engine workflow");

  const yWorkflows = toYWorkflows(now);
  const live = captureSnapshot(yWorkflows);
  const baseline = runBaseline(
    run,
    live,
    Array.from(yWorkflows.values()).map(rebuildWorkflow),
  );
  if (!isSnapshotDifferent(baseline, live)) return undefined;
  const onCanvas = new Set(
    now.flatMap((wf) => wf.nodes ?? []).map((n) => n.id),
  );
  return computeStaleNodesFromDiff(baseline, live, yWorkflows)
    .filter((id) => onCanvas.has(id))
    .sort();
};

describe("runBaseline", () => {
  test("finds nothing when the canvas is as the run saw it", () => {
    expect(staleSince([chain()], [chain()])).toBeUndefined();
  });

  test("reads the run's main graph under the id the engine gave it", () => {
    const run = createEngineReadyWorkflow("Project", [], [chain()]);
    expect(run?.entryGraphId).not.toBe(DEFAULT_ENTRY_GRAPH_ID);
    expect(staleSince([chain()], [chain()])).toBeUndefined();
  });

  test("marks a changed action and everything after it", () => {
    const now = chain();
    now.nodes = now.nodes?.map((n) =>
      n.id === "A" ? node("A", { value: 2 }) : n,
    );

    expect(staleSince([chain()], [now])).toEqual(["A", "B", "C"]);
  });

  test("clears once a change is put back", () => {
    const changed = chain();
    changed.nodes = changed.nodes?.map((n) =>
      n.id === "A" ? node("A", { value: 2 }) : n,
    );
    const putBack = chain();

    expect(staleSince([changed], [putBack])).toEqual(["A", "B", "C"]);
    expect(staleSince([chain()], [putBack])).toBeUndefined();
  });

  test("marks what came after a deleted action", () => {
    const now = main([node("A", { value: 1 }), node("C")], []);

    expect(staleSince([chain()], [now])).toEqual(["C"]);
  });

  test("marks an action that gained a new input", () => {
    const now = chain();
    now.nodes = [...(now.nodes ?? []), node("X")];
    now.edges = [...(now.edges ?? []), edge("X", "B")];

    expect(staleSince([chain()], [now])).toEqual(["B", "C"]);
  });

  test("ignores actions a run to a selected action left out", () => {
    const now = chain();
    now.nodes = now.nodes?.map((n) =>
      n.id === "C" ? node("C", { value: 9 }) : n,
    );

    expect(staleSince([chain()], [now], { endNodeId: "B" })).toBeUndefined();
  });

  test("marks an action disabled since the run", () => {
    const now = chain();
    now.nodes = now.nodes?.map((n) =>
      n.id === "A" ? node("A", { value: 1 }, { isDisabled: true }) : n,
    );

    expect(staleSince([chain()], [now])).toEqual(["A", "B", "C"]);
  });

  test("leaves an action that was disabled at run time alone until it is enabled", () => {
    const withD = (isDisabled: boolean) => {
      const wf = chain();
      wf.nodes = [...(wf.nodes ?? []), node("D", {}, { isDisabled })];
      wf.edges = [...(wf.edges ?? []), edge("D", "B")];
      return wf;
    };

    expect(staleSince([withD(true)], [withD(true)])).toBeUndefined();
    expect(staleSince([withD(true)], [withD(false)])).toEqual(["B", "C"]);
  });

  test("ignores notes, which never run", () => {
    const now = chain();
    now.nodes = [
      ...(now.nodes ?? []),
      node("note", {}, { officialName: "note" }, "note"),
    ];

    expect(staleSince([chain()], [now])).toBeUndefined();
  });

  test("follows a change out of a subworkflow", () => {
    const subworkflowNode = node(
      "S",
      {},
      {
        officialName: "Subworkflow",
        subworkflowId: "sub",
        pseudoInputs: [{ nodeId: "IR", portName: "in" }],
        pseudoOutputs: [{ nodeId: "OR", portName: "out" }],
      },
      "subworkflow",
    );
    const graphs = (xValue: number): Workflow[] => [
      main(
        [node("A"), subworkflowNode, node("C")],
        [edge("A", "S"), edge("S", "C")],
      ),
      {
        id: "sub",
        name: "Sub",
        nodes: [
          node("IR", {}, { officialName: "InputRouter" }),
          node("X", { value: xValue }),
          node("OR", {}, { officialName: "OutputRouter" }),
        ],
        edges: [edge("IR", "X"), edge("X", "OR")],
      },
    ];

    expect(staleSince(graphs(1), graphs(1))).toBeUndefined();
    expect(staleSince(graphs(1), graphs(2))).toEqual(
      expect.arrayContaining(["X", "OR", "S", "C"]),
    );
    expect(staleSince(graphs(1), graphs(2))).not.toContain("A");
  });
});
