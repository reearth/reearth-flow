import { useEffect, useMemo, useRef } from "react";
import type * as Y from "yjs";

import { useJob } from "@flow/lib/gql/job";
import { useDebugRunJob, useDebugRuns } from "@flow/lib/indexedDB";
import { rebuildWorkflow } from "@flow/lib/yjs/conversions";
import type { YEdgesMap, YNodesMap, YWorkflow } from "@flow/lib/yjs/types";
import type { GraphSnapshot, JobState } from "@flow/stores";
import { useCurrentProject } from "@flow/stores";
import { sortedJsonStringify } from "@flow/utils/sortedJsonStringify";

import { runBaseline } from "./runBaseline";

// Records the full graph state at a point in time — node param hashes,
// topology (node/edge sets), and subworkflow boundary bridges.
export function captureSnapshot(yWorkflows: Y.Map<YWorkflow>): GraphSnapshot {
  const nodeHashes: GraphSnapshot["nodeHashes"] = {};
  const nodeIds: GraphSnapshot["nodeIds"] = {};
  const edgeSignatures: GraphSnapshot["edgeSignatures"] = {};
  const subworkflowBridges: GraphSnapshot["subworkflowBridges"] = [];

  yWorkflows.forEach((yWorkflow, workflowId) => {
    const yNodes = yWorkflow.get("nodes") as YNodesMap | undefined;
    const yEdges = yWorkflow.get("edges") as YEdgesMap | undefined;

    nodeHashes[workflowId] = {};
    const wfNodeIds: string[] = [];

    yNodes?.forEach((yNode, nodeId) => {
      wfNodeIds.push(nodeId);
      const yData = yNode.get("data") as Y.Map<any> | undefined;
      const params = yData?.get("params") ?? {};
      const isDisabled = yData?.get("isDisabled") ?? false;
      nodeHashes[workflowId][nodeId] = sortedJsonStringify({
        params,
        isDisabled,
      });

      const isSubworkflow = !!(
        yData?.get("subworkflowId") as Y.Text | undefined
      )?.toString();
      if (isSubworkflow) {
        const pseudoOutputs = yData?.get("pseudoOutputs") as
          Y.Array<Y.Map<any>> | undefined;
        pseudoOutputs?.forEach((po) => {
          const routerId = (po.get("nodeId") as Y.Text | undefined)?.toString();
          if (routerId) subworkflowBridges.push([routerId, nodeId]);
        });

        const pseudoInputs = yData?.get("pseudoInputs") as
          Y.Array<Y.Map<any>> | undefined;
        pseudoInputs?.forEach((pi) => {
          const routerId = (pi.get("nodeId") as Y.Text | undefined)?.toString();
          if (routerId) subworkflowBridges.push([nodeId, routerId]);
        });
      }
    });

    nodeIds[workflowId] = wfNodeIds.sort();

    const sigs: string[] = [];
    yEdges?.forEach((yEdge, edgeId) => {
      const source =
        (yEdge.get("source") as Y.Text | undefined)?.toString() ?? "";
      const target =
        (yEdge.get("target") as Y.Text | undefined)?.toString() ?? "";
      sigs.push(`${edgeId}:${source}→${target}`);
    });
    edgeSignatures[workflowId] = sigs.sort();
  });

  return { nodeHashes, nodeIds, edgeSignatures, subworkflowBridges };
}

// Short-circuits on first difference found — workflow set, node set,
// edge topology, then individual node param hashes.
export function isSnapshotDifferent(
  a: GraphSnapshot,
  b: GraphSnapshot,
): boolean {
  const aWfIds = Object.keys(a.nodeIds).sort();
  const bWfIds = Object.keys(b.nodeIds).sort();
  if (JSON.stringify(aWfIds) !== JSON.stringify(bWfIds)) return true;

  for (const wfId of aWfIds) {
    if (JSON.stringify(a.nodeIds[wfId]) !== JSON.stringify(b.nodeIds[wfId]))
      return true;
    if (
      JSON.stringify(a.edgeSignatures[wfId]) !==
      JSON.stringify(b.edgeSignatures[wfId])
    )
      return true;
    const aHashes = a.nodeHashes[wfId] ?? {};
    const bHashes = b.nodeHashes[wfId] ?? {};
    for (const nodeId of a.nodeIds[wfId]) {
      if (aHashes[nodeId] !== bHashes[nodeId]) return true;
    }
  }
  return false;
}

// Each edge's target in one workflow when the snapshot was taken, by edge id.
function snapshotEdgeTargets(
  snapshot: GraphSnapshot,
  workflowId: string,
): Map<string, string> {
  const targets = new Map<string, string>();
  for (const sig of snapshot.edgeSignatures[workflowId] ?? []) {
    const colonIdx = sig.indexOf(":");
    const rest = sig.slice(colonIdx + 1);
    const arrowIdx = rest.indexOf("→");
    const target = arrowIdx !== -1 ? rest.slice(arrowIdx + 1) : "";
    if (target) targets.set(sig.slice(0, colonIdx), target);
  }
  return targets;
}

// Builds adjacency from a stored snapshot — used specifically for deleted nodes,
// where we need the OLD graph topology to find what was downstream of them.
function buildAdjacencyFromSnapshot(
  snapshot: GraphSnapshot,
): Map<string, Set<string>> {
  const adj = new Map<string, Set<string>>();

  for (const wfId of Object.keys(snapshot.edgeSignatures)) {
    for (const sig of snapshot.edgeSignatures[wfId]) {
      const colonIdx = sig.indexOf(":");
      const rest = sig.slice(colonIdx + 1);
      const arrowIdx = rest.indexOf("→");
      if (arrowIdx === -1) continue;
      const source = rest.slice(0, arrowIdx);
      const target = rest.slice(arrowIdx + 1);
      if (source && target) {
        if (!adj.has(source)) adj.set(source, new Set());
        adj.get(source)?.add(target);
      }
    }
  }

  for (const [from, to] of snapshot.subworkflowBridges ?? []) {
    if (!adj.has(from)) adj.set(from, new Set());
    adj.get(from)?.add(to);
  }

  return adj;
}

// Builds adjacency from live Yjs state — used for the current graph topology.
function buildAdjacency(
  yWorkflows: Y.Map<YWorkflow>,
): Map<string, Set<string>> {
  const adj = new Map<string, Set<string>>();

  yWorkflows.forEach((yWorkflow) => {
    const yEdges = yWorkflow.get("edges") as YEdgesMap | undefined;
    yEdges?.forEach((yEdge) => {
      const source = (yEdge.get("source") as Y.Text | undefined)?.toString();
      const target = (yEdge.get("target") as Y.Text | undefined)?.toString();
      if (source && target) {
        if (!adj.has(source)) adj.set(source, new Set());
        adj.get(source)?.add(target);
      }
    });

    const yNodes = yWorkflow.get("nodes") as YNodesMap | undefined;
    yNodes?.forEach((yNode, nodeId) => {
      const yData = yNode.get("data") as Y.Map<any> | undefined;
      if (!(yData?.get("subworkflowId") as Y.Text | undefined)?.toString())
        return;

      const pseudoOutputs = yData?.get("pseudoOutputs") as
        Y.Array<Y.Map<any>> | undefined;
      pseudoOutputs?.forEach((po) => {
        const routerId = (po.get("nodeId") as Y.Text | undefined)?.toString();
        if (routerId) {
          if (!adj.has(routerId)) adj.set(routerId, new Set());
          adj.get(routerId)?.add(nodeId);
        }
      });

      const pseudoInputs = yData?.get("pseudoInputs") as
        Y.Array<Y.Map<any>> | undefined;
      pseudoInputs?.forEach((pi) => {
        const routerId = (pi.get("nodeId") as Y.Text | undefined)?.toString();
        if (routerId) {
          if (!adj.has(nodeId)) adj.set(nodeId, new Set());
          adj.get(nodeId)?.add(routerId);
        }
      });
    });
  });

  return adj;
}

// Traverses the graph downstream from startId, following directed edges.
// The start node itself is included — a changed node is stale along with its descendants.
function bfsDownstream(
  startId: string,
  adj: Map<string, Set<string>>,
): Set<string> {
  const visited = new Set<string>();
  const queue = [startId];
  let i = 0;
  while (i < queue.length) {
    const current = queue[i++];
    if (visited.has(current)) continue;
    visited.add(current);
    adj.get(current)?.forEach((next) => queue.push(next));
  }
  return visited;
}

// Recomputes stale nodes from scratch by comparing a run's snapshot with the
// current state, for when there are no granular Yjs events to go on.
export function computeStaleNodesFromDiff(
  snapshot: GraphSnapshot,
  current: GraphSnapshot,
  yWorkflows: Y.Map<YWorkflow>,
): string[] {
  const changedNodeIds = new Set<string>();
  const changedEdgeTargets = new Set<string>();

  const deletedNodeIds = new Set<string>();

  const extractTarget = (sig: string): string | undefined => {
    const rest = sig.slice(sig.indexOf(":") + 1);
    const arrowIdx = rest.indexOf("→");
    return arrowIdx !== -1 ? rest.slice(arrowIdx + 1) : undefined;
  };

  for (const wfId of Object.keys(snapshot.nodeHashes)) {
    const snapHashes = snapshot.nodeHashes[wfId] ?? {};
    const currHashes = current.nodeHashes[wfId] ?? {};
    const currNodeIds = new Set(current.nodeIds[wfId] ?? []);

    for (const nodeId of Object.keys(snapHashes)) {
      if (!currNodeIds.has(nodeId)) {
        deletedNodeIds.add(nodeId);
      } else if (snapHashes[nodeId] !== currHashes[nodeId]) {
        changedNodeIds.add(nodeId);
      }
    }

    const snapSigs = new Set(snapshot.edgeSignatures[wfId] ?? []);
    const currSigs = new Set(current.edgeSignatures[wfId] ?? []);

    for (const sig of snapSigs) {
      if (!currSigs.has(sig)) {
        const target = extractTarget(sig);
        if (target) changedEdgeTargets.add(target);
      }
    }
    for (const sig of currSigs) {
      if (!snapSigs.has(sig)) {
        const target = extractTarget(sig);
        if (target) changedEdgeTargets.add(target);
      }
    }
  }

  const adj = buildAdjacency(yWorkflows);
  const staleIds = new Set<string>();

  for (const id of [...changedNodeIds, ...changedEdgeTargets]) {
    bfsDownstream(id, adj).forEach((n) => staleIds.add(n));
  }

  if (deletedNodeIds.size > 0) {
    const oldAdj = buildAdjacencyFromSnapshot(snapshot);
    for (const nodeId of deletedNodeIds) {
      bfsDownstream(nodeId, oldAdj).forEach((n) => {
        if (!deletedNodeIds.has(n)) staleIds.add(n);
      });
    }
  }

  return Array.from(staleIds);
}

// Filters out Yjs events that can't affect staleness — position moves, label renames, etc.
function isRelevantYjsEvent(event: Y.YEvent<any>): boolean {
  const path = event.path as string[];
  if (path[1] === "edges") return true;
  if (path[1] === "nodes") {
    if (path.length === 2) return true;
    if (path.length >= 4 && path[3] === "data") {
      let relevant = false;
      event.changes.keys.forEach((_, key) => {
        if (key === "params" || key === "isDisabled") relevant = true;
      });
      return relevant;
    }
    return false;
  }
  return false;
}

type UpdateDebugJob = ReturnType<typeof useDebugRunJob>["updateDebugJob"];

// Only touches the run the edits were measured against, never one started since.
function patchRun(
  updateDebugJob: UpdateDebugJob,
  jobId: string,
  patch: (job: JobState) => Partial<JobState>,
) {
  return updateDebugJob((prev) =>
    prev?.jobId === jobId ? { ...prev, ...patch(prev) } : prev,
  );
}

export default function useGraphStaleness({
  yWorkflows,
  undoManager,
}: {
  yWorkflows: Y.Map<YWorkflow>;
  undoManager: Y.UndoManager | null;
}) {
  const [currentProject] = useCurrentProject();
  const { debugJob, updateDebugJob } = useDebugRunJob(currentProject?.id);
  const { ownRun } = useDebugRuns(currentProject?.id);

  // A run this browser didn't start is measured from the workflow it ran,
  // which has to be fetched before anything can be marked.
  const awaitingBaseline =
    !!debugJob && debugJob.jobId !== ownRun?.jobId && !debugJob.baseline;
  const { useGetJobWorkflow } = useJob();
  const { workflow, isError } = useGetJobWorkflow(
    debugJob?.jobId,
    awaitingBaseline,
  );
  // A workflow that can't be read, after the query's retries, is handled as
  // one the server doesn't have.
  const runWorkflow = isError ? null : workflow;

  const debugJobRef = useRef<JobState | undefined>(undefined);
  const updateDebugJobRef = useRef(updateDebugJob);
  const undoManagerRef = useRef(undoManager);
  const awaitingBaselineRef = useRef(awaitingBaseline);
  // Cached so we don't rebuild the adjacency map on every param-only change event.
  // Invalidated whenever topology changes (edge/node add or delete) or on undo/redo.
  const adjacencyRef = useRef<Map<string, Set<string>> | null>(null);

  // Sync all mutable values into refs on every render so the Yjs event handlers
  // always read the latest values without being listed as effect dependencies.
  useEffect(() => {
    debugJobRef.current = debugJob;
    updateDebugJobRef.current = updateDebugJob;
    undoManagerRef.current = undoManager;
    awaitingBaselineRef.current = awaitingBaseline;
  });

  const prevJobIdRef = useRef<string | undefined>(undefined);
  // The canvas when a run started elsewhere was opened, to fall back on if
  // its workflow can't be read.
  const openedSnapshotRef = useRef<
    { jobId: string; snapshot: GraphSnapshot } | undefined
  >(undefined);

  useEffect(() => {
    const jobId = debugJob?.jobId;

    if (!jobId) {
      prevJobIdRef.current = undefined;
      return;
    }

    if (jobId === prevJobIdRef.current) return;
    prevJobIdRef.current = jobId;
    if (awaitingBaselineRef.current) {
      openedSnapshotRef.current = {
        jobId,
        snapshot: captureSnapshot(yWorkflows),
      };
      return;
    }

    const existingSnapshot = debugJobRef.current?.graphSnapshot;
    const currentSnapshot = captureSnapshot(yWorkflows);

    if (!existingSnapshot) {
      patchRun(updateDebugJobRef.current, jobId, () => ({
        graphSnapshot: currentSnapshot,
        isRunStale: false,
        staleNodeIds: [],
      }));
      return;
    }

    if (!isSnapshotDifferent(existingSnapshot, currentSnapshot)) {
      if (debugJobRef.current?.isRunStale) {
        patchRun(updateDebugJobRef.current, jobId, () => ({
          isRunStale: false,
          staleNodeIds: [],
        }));
      }
      return;
    }

    const staleNodeIds = computeStaleNodesFromDiff(
      existingSnapshot,
      currentSnapshot,
      yWorkflows,
    );
    patchRun(updateDebugJobRef.current, jobId, () => ({
      isRunStale: true,
      staleNodeIds,
    }));
  }, [debugJob?.jobId, yWorkflows]);

  // Measures a run started elsewhere once its workflow arrives. With none to
  // read, it is measured from the canvas as it was when the run was opened.
  useEffect(() => {
    const jobId = debugJob?.jobId;
    if (!jobId || !awaitingBaseline || runWorkflow === undefined) return;

    const currentSnapshot = captureSnapshot(yWorkflows);
    const snapshot = runWorkflow
      ? runBaseline(
          runWorkflow,
          currentSnapshot,
          Array.from(yWorkflows.values()).map(rebuildWorkflow),
        )
      : openedSnapshotRef.current?.jobId === jobId
        ? openedSnapshotRef.current.snapshot
        : currentSnapshot;
    const isRunStale = isSnapshotDifferent(snapshot, currentSnapshot);
    patchRun(updateDebugJobRef.current, jobId, () => ({
      baseline: runWorkflow ? "run" : "unavailable",
      graphSnapshot: snapshot,
      isRunStale,
      staleNodeIds: isRunStale
        ? computeStaleNodesFromDiff(snapshot, currentSnapshot, yWorkflows)
        : [],
    }));
  }, [debugJob?.jobId, awaitingBaseline, runWorkflow, yWorkflows]);

  // Main staleness detector — listens to all Yjs graph changes via observeDeep.
  // On each relevant change, BFS downstream from the affected nodes and
  // accumulates into staleNodeIds.
  useEffect(() => {
    adjacencyRef.current = null;

    const handleGraphChange = (events: Y.YEvent<any>[]) => {
      const job = debugJobRef.current;
      if (!job?.jobId || !job.graphSnapshot || awaitingBaselineRef.current)
        return;

      // Skip changes that originated from undo/redo — handled separately below.
      const um = undoManagerRef.current;
      if (um && events.some((e) => e.transaction.origin === um)) return;

      if (!events.some(isRelevantYjsEvent)) return;

      // If the graph is back to the exact run-time state, clear staleness.
      const currentSnapshot = captureSnapshot(yWorkflows);
      if (!isSnapshotDifferent(job.graphSnapshot, currentSnapshot)) {
        patchRun(updateDebugJobRef.current, job.jobId, () => ({
          isRunStale: false,
          staleNodeIds: [],
        }));
        return;
      }

      const runSnapshot = job.graphSnapshot;
      const runEdgeTargets = new Map<string, Map<string, string>>();
      const runEdgeTarget = (workflowId: string, edgeId: string) => {
        let targets = runEdgeTargets.get(workflowId);
        if (!targets) {
          targets = snapshotEdgeTargets(runSnapshot, workflowId);
          runEdgeTargets.set(workflowId, targets);
        }
        return targets.get(edgeId);
      };
      const changedParamNodeIds = new Set<string>();
      const deletedNodeIds = new Set<string>();
      const changedEdgeTargets = new Set<string>();

      for (const event of events) {
        const path = event.path as string[];

        if (path.length >= 2 && path[1] === "nodes") {
          if (path.length === 2) {
            event.changes.keys.forEach((change, nodeId) => {
              if (change.action === "delete") deletedNodeIds.add(nodeId);
            });
          } else if (path.length >= 4 && path[3] === "data") {
            const nodeId = path[2];
            event.changes.keys.forEach((change, key) => {
              if (
                (key === "params" || key === "isDisabled") &&
                change.action !== "delete"
              ) {
                changedParamNodeIds.add(nodeId);
              }
            });
          }
        } else if (path.length === 2 && path[1] === "edges") {
          const workflowId = path[0];
          const yEdges = yWorkflows.get(workflowId)?.get("edges") as
            YEdgesMap | undefined;

          event.changes.keys.forEach((change, edgeId) => {
            if (change.action === "delete" || change.action === "update") {
              const oldTarget = runEdgeTarget(workflowId, edgeId);
              if (oldTarget) changedEdgeTargets.add(oldTarget);
            }
            if (change.action === "add" || change.action === "update") {
              const newTarget = (
                yEdges?.get(edgeId)?.get("target") as Y.Text | undefined
              )?.toString();
              if (newTarget) changedEdgeTargets.add(newTarget);
            }
          });
        }
      }

      const affectsTopology = events.some((e) => {
        const p = e.path as string[];
        return (
          (p[1] === "edges" && p.length === 2) ||
          (p[1] === "nodes" && p.length === 2)
        );
      });
      if (affectsTopology || !adjacencyRef.current) {
        adjacencyRef.current = buildAdjacency(yWorkflows);
      }
      const adj = adjacencyRef.current;
      const staleIds = new Set<string>();

      for (const id of [...changedParamNodeIds, ...changedEdgeTargets]) {
        bfsDownstream(id, adj).forEach((n) => staleIds.add(n));
      }

      if (deletedNodeIds.size > 0) {
        const oldAdj = buildAdjacencyFromSnapshot(job.graphSnapshot);
        for (const nodeId of deletedNodeIds) {
          bfsDownstream(nodeId, oldAdj).forEach((n) => {
            if (!deletedNodeIds.has(n)) staleIds.add(n);
          });
        }
      }

      patchRun(updateDebugJobRef.current, job.jobId, (j) => ({
        isRunStale: true,
        staleNodeIds: Array.from(
          new Set([...(j.staleNodeIds ?? []), ...staleIds]),
        ),
      }));
    };

    yWorkflows.observeDeep(handleGraphChange);
    return () => {
      yWorkflows.unobserveDeep(handleGraphChange);
      adjacencyRef.current = null;
    };
  }, [yWorkflows]);

  // Undo/redo handler — fires on "stack-item-popped" (both undo and redo).
  // Unlike normal edits, undo/redo can restore deleted nodes/edges, so we
  // always do a full snapshot diff and REPLACE staleNodeIds (not accumulate).
  useEffect(() => {
    if (!undoManager) return;

    const handleUndoRedo = () => {
      const job = debugJobRef.current;
      if (!job?.jobId || !job.graphSnapshot || awaitingBaselineRef.current)
        return;

      adjacencyRef.current = null;

      const currentSnapshot = captureSnapshot(yWorkflows);

      if (!isSnapshotDifferent(job.graphSnapshot, currentSnapshot)) {
        patchRun(updateDebugJobRef.current, job.jobId, () => ({
          isRunStale: false,
          staleNodeIds: [],
        }));
      } else {
        const staleNodeIds = computeStaleNodesFromDiff(
          job.graphSnapshot,
          currentSnapshot,
          yWorkflows,
        );
        patchRun(updateDebugJobRef.current, job.jobId, () => ({
          isRunStale: true,
          staleNodeIds,
        }));
      }
    };

    undoManager.on("stack-item-popped", handleUndoRedo);
    return () => undoManager.off("stack-item-popped", handleUndoRedo);
  }, [undoManager, yWorkflows]);

  const staleIdsKey =
    !awaitingBaseline && debugJob?.isRunStale
      ? (debugJob.staleNodeIds ?? []).slice().sort().join("\0")
      : "";

  const staleNodeIds = useMemo(
    () =>
      staleIdsKey
        ? new Set<string>(staleIdsKey.split("\0"))
        : new Set<string>(),
    [staleIdsKey],
  );

  return { staleNodeIds };
}
