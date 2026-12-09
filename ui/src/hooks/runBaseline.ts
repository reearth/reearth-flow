import { DEFAULT_ENTRY_GRAPH_ID } from "@flow/global-constants";
import type { GraphSnapshot } from "@flow/stores";
import type {
  EngineReadyEdge,
  EngineReadyWorkflow,
  Workflow,
} from "@flow/types";
import { sortedJsonStringify } from "@flow/utils/sortedJsonStringify";
import { createSubGraphs } from "@flow/utils/toEngineWorkflow/createSubGraphs";

const edgeSignature = (edge: EngineReadyEdge) =>
  `${edge.id}:${edge.from}→${edge.to}`;

/**
 * The graph as a run saw it, built from the workflow the run sent to the engine,
 * for measuring which actions the canvas has changed since. Only the actions the
 * run included and the connections into them can differ from `live`, so edits to
 * anything the run left out, such as notes or disabled actions, never count.
 */
export function runBaseline(
  run: EngineReadyWorkflow,
  live: GraphSnapshot,
  liveWorkflows: Workflow[],
): GraphSnapshot {
  // The canvas in the form the engine would get it now, to compare like with like.
  const liveGraphs = new Map(
    createSubGraphs(liveWorkflows).map((graph) => [graph.id, graph]),
  );
  const baseline: GraphSnapshot = {
    nodeHashes: Object.fromEntries(
      Object.entries(live.nodeHashes).map(([wfId, hashes]) => [
        wfId,
        { ...hashes },
      ]),
    ),
    nodeIds: { ...live.nodeIds },
    edgeSignatures: { ...live.edgeSignatures },
    subworkflowBridges: live.subworkflowBridges,
  };

  for (const graph of run.graphs) {
    // The engine gets the main graph under a new id for every run.
    const wfId =
      graph.id === run.entryGraphId ? DEFAULT_ENTRY_GRAPH_ID : graph.id;
    const liveGraph = liveGraphs.get(wfId);
    const liveNodes = new Map(liveGraph?.nodes.map((node) => [node.id, node]));
    const hashes = (baseline.nodeHashes[wfId] ??= {});
    const nodeIds = new Set(baseline.nodeIds[wfId]);
    const ran = new Set<string>();

    for (const node of graph.nodes) {
      ran.add(node.id);
      nodeIds.add(node.id);
      const liveNode = liveNodes.get(node.id);
      const unchanged =
        liveNode &&
        hashes[node.id] !== undefined &&
        sortedJsonStringify(liveNode.with ?? {}) ===
          sortedJsonStringify(node.with ?? {});
      if (!unchanged) {
        hashes[node.id] = sortedJsonStringify({
          params: node.with ?? {},
          isDisabled: false,
        });
      }
    }
    baseline.nodeIds[wfId] = [...nodeIds].sort();

    // Connections the engine would get into an action the run included come
    // from the run; every other connection is left as it is now.
    const liveEngineEdgeIds = new Set(liveGraph?.edges.map((edge) => edge.id));
    const kept = (baseline.edgeSignatures[wfId] ?? []).filter((signature) => {
      const edgeId = signature.slice(0, signature.indexOf(":"));
      const target = signature.slice(signature.indexOf("→") + 1);
      return !liveEngineEdgeIds.has(edgeId) || !ran.has(target);
    });
    baseline.edgeSignatures[wfId] = [
      ...new Set([...kept, ...graph.edges.map(edgeSignature)]),
    ].sort();
  }

  return baseline;
}
