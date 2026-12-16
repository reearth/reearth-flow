import { useReactFlow } from "@xyflow/react";
import type { MouseEvent } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useY } from "react-yjs";
import { Map as YMap } from "yjs";

import { DEFAULT_ENTRY_GRAPH_ID } from "@flow/global-constants";
import { rebuildWorkflow } from "@flow/lib/yjs/conversions";
import type { YWorkflow } from "@flow/lib/yjs/types";
import useWorkflowTabs from "@flow/lib/yjs/useWorkflowTabs";
import type { Edge, Node } from "@flow/types";
import { toFinitePosition } from "@flow/utils/toFinitePosition";

export default ({ yWorkflows }: { yWorkflows: YMap<YWorkflow> }) => {
  const { fitView } = useReactFlow();

  const [selectedNodeIds] = useState<string[]>([]);
  const [openNode, setOpenNode] = useState<Node | undefined>(undefined);
  const [currentWorkflowId, setCurrentWorkflowId] = useState(
    DEFAULT_ENTRY_GRAPH_ID,
  );

  const isMainWorkflow = currentWorkflowId === DEFAULT_ENTRY_GRAPH_ID;

  const rawWorkflows = Array.from(yWorkflows.entries()).map(([, yw]) =>
    rebuildWorkflow(yw),
  );

  const currentYWorkflow = yWorkflows.get(currentWorkflowId);

  const rawNodes = useY(currentYWorkflow?.get("nodes") ?? new YMap()) as Record<
    string,
    Node
  >;

  // Non-persistant state needs to be managed here
  const nodes = useMemo(
    () =>
      Object.values(rawNodes).map((node) => ({
        ...node,
        // Sanitize non-finite positions so a poisoned doc cannot crash the
        // canvas with a NaN viewport (React #185).
        position: toFinitePosition(node.position),
        selected:
          selectedNodeIds.includes(node.id) && !node.selected
            ? true
            : (node.selected ?? false),
      })),
    [rawNodes, selectedNodeIds],
  );

  const rawEdges = useY(currentYWorkflow?.get("edges") ?? new YMap()) as Record<
    string,
    Edge
  >;

  const edges = useMemo(() => Object.values(rawEdges), [rawEdges]);

  const {
    openWorkflows,
    handleWorkflowOpen,
    handleWorkflowClose,
    handleCurrentWorkflowIdChange,
  } = useWorkflowTabs({
    currentWorkflowId,
    rawWorkflows,
    setCurrentWorkflowId,
  });

  useEffect(() => {
    fitView({ padding: "16.7%" });
  }, [fitView]);

  const handleOpenNode = useCallback(
    (nodeId?: string) => {
      if (!nodeId) {
        setOpenNode(undefined);
      } else {
        setOpenNode((on) =>
          on?.id === nodeId ? undefined : nodes.find((n) => n.id === nodeId),
        );
      }
    },
    [nodes, setOpenNode],
  );

  const handleNodeSettings = useCallback(
    (_e: MouseEvent | undefined, nodeId: string) => {
      handleOpenNode(nodeId);
    },
    [handleOpenNode],
  );

  return {
    currentWorkflowId,
    nodes,
    edges,
    openWorkflows,
    openNode,
    isMainWorkflow,
    handleOpenNode,
    handleNodeSettings,
    handleWorkflowOpen,
    handleWorkflowClose,
    handleCurrentWorkflowIdChange,
  };
};
