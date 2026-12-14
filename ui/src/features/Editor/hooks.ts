import { useReactFlow } from "@xyflow/react";
import type { OnConnectStart } from "@xyflow/react";
import type { MouseEvent } from "react";
import { useCallback, useMemo, useRef, useState } from "react";
import { useHotkeys } from "react-hotkeys-hook";
import { useY } from "react-yjs";
import type { Awareness } from "y-protocols/awareness";
import type { Doc, UndoManager as YUndoManager } from "yjs";
import { Map as YMap } from "yjs";

import {
  DEFAULT_ENTRY_GRAPH_ID,
  EDITOR_HOT_KEYS,
} from "@flow/global-constants";
import {
  useDeploymentChanges,
  useGraphStaleness,
  useProjectExport,
  useProjectLock,
  useProjectSave,
  useProjectShare,
} from "@flow/hooks";
import { usePermissions } from "@flow/lib/permissions";
import {
  useAwarenessPresence,
  useSpotlightUser,
  useYjsStore,
} from "@flow/lib/yjs";
import type { YWorkflow } from "@flow/lib/yjs/types";
import useWorkflowTabs from "@flow/lib/yjs/useWorkflowTabs";
import { useCurrentProject } from "@flow/stores";
import type { Algorithm, Direction, Edge, Node } from "@flow/types";
import { toFinitePosition } from "@flow/utils/toFinitePosition";

import useCanvasCopyPaste from "./useCanvasCopyPaste";
import useDebugRun from "./useDebugRun";
import useDeployment from "./useDeployment";
import usePreviewSchema from "./usePreviewSchema";
import useUIState from "./useUIState";
import useWorkflowFitView from "./useWorkflowFitView";

export default ({
  yDoc,
  yWorkflows,
  yAwareness,
  undoManager,
  undoTrackerActionWrapper,
}: {
  yDoc: Doc | null;
  yWorkflows: YMap<YWorkflow>;
  yAwareness: Awareness;
  undoManager: YUndoManager | null;
  undoTrackerActionWrapper: (
    callback: () => void,
    originPrepend?: string,
  ) => void;
}) => {
  const { fitView } = useReactFlow();
  const permissions = usePermissions();
  const [currentWorkflowId, setCurrentWorkflowId] = useState<string>(
    DEFAULT_ENTRY_GRAPH_ID,
  );

  const [selectedNodeIds, setSelectedNodeIds] = useState<string[]>([]);
  const [selectedEdgeIds, setSelectedEdgeIds] = useState<string[]>([]);

  const [openNodeId, setOpenNodeId] = useState<string | undefined>(undefined);

  useWorkflowFitView(currentWorkflowId);

  const {
    canUndo,
    canRedo,
    rawWorkflows,
    currentYWorkflow,
    handleYWorkflowAdd,
    handleYWorkflowAddFromSelection,
    handleYWorkflowUpdate,
    handleYNodesAdd,
    handleYNodesChange,
    handleYNodesDataUpdate,
    handleYNodeSchemaUpdate,
    handleYEdgesAdd,
    handleYEdgesChange,
    handleYWorkflowUndo,
    handleYWorkflowRedo,
    handleYWorkflowRename,
    handleYLayoutChange,
  } = useYjsStore({
    currentWorkflowId,
    yWorkflows,
    undoManager,
    setSelectedNodeIds,
    setSelectedEdgeIds,
    undoTrackerActionWrapper,
  });

  const { handleProjectExport } = useProjectExport();

  const [currentProject] = useCurrentProject();

  const { handleProjectSnapshotSave, isSaving } = useProjectSave({
    projectId: currentProject?.id,
  });

  const [showBeforeDeleteDialog, setShowBeforeDeleteDialog] =
    useState<boolean>(false);
  const deferredDeleteRef = useRef<{
    resolve: (val: boolean) => void;
  } | null>(null);

  const rawNodes = useY(currentYWorkflow?.get("nodes") ?? new YMap()) as Record<
    string,
    Node
  >;

  // Non-persistant state needs to be managed here
  const nodes = useMemo(
    () =>
      Object.values(rawNodes)
        .map((node) => ({
          ...node,
          // A non-finite position persisted in the doc would give ReactFlow a
          // NaN viewport and crash the canvas (React #185). Sanitize on read.
          position: toFinitePosition(node.position),
          selected:
            selectedNodeIds.includes(node.id) && !node.selected
              ? true
              : (node.selected ?? false),
        }))
        .sort((a, b) => {
          // React Flow needs batch nodes to be rendered first
          if (a.type === "batch" && b.type !== "batch") return -1;
          if (a.type !== "batch" && b.type === "batch") return 1;
          return 0;
        }),
    [rawNodes, selectedNodeIds],
  );

  // Derived reactively from nodes so remote Yjs param changes update the dialog live
  const openNode = useMemo(
    () => (openNodeId ? nodes.find((n) => n.id === openNodeId) : undefined),
    [nodes, openNodeId],
  );

  const rawEdges = useY(currentYWorkflow?.get("edges") ?? new YMap()) as Record<
    string,
    Edge
  >;

  // Non-persistant state needs to be managed here
  const edges = useMemo(
    () =>
      Object.values(rawEdges).map((edge) => {
        const sourceNode = nodes.find((n) => n.id === edge.source);
        const targetNode = nodes.find((n) => n.id === edge.target);
        const sourceIsCollapsed = sourceNode?.data?.isCollapsed;
        const targetIsCollapsed = targetNode?.data?.isCollapsed;

        return {
          ...edge,
          selected:
            selectedEdgeIds.includes(edge.id) && !edge.selected
              ? true
              : (edge.selected ?? false),
          reconnectable: !(sourceIsCollapsed || targetIsCollapsed),
        };
      }),
    [rawEdges, selectedEdgeIds, nodes],
  );

  const {
    openWorkflows,
    openWorkflowIds,
    isMainWorkflow,
    getWorkflowLineage,
    handleWorkflowOpen,
    handleWorkflowClose,
    handleCurrentWorkflowIdChange,
    setWorkflowsNames,
  } = useWorkflowTabs({
    currentWorkflowId,
    rawWorkflows,
    setCurrentWorkflowId,
  });

  // Passed to editor context so needs to be a ref
  const handleNodeSettingsClickRef =
    useRef<(e: MouseEvent | undefined, nodeId: string) => void>(undefined);

  const handleNodeSettings = useCallback(
    (e: MouseEvent | undefined, nodeId: string) =>
      handleNodeSettingsClickRef.current?.(e, nodeId),
    [],
  );

  const { handleCopy, handleCut, handlePaste } = useCanvasCopyPaste({
    nodes,
    edges,
    rawWorkflows,
    currentWorkflowId,
    isMainWorkflow,
    handleWorkflowUpdate: handleYWorkflowUpdate,
    handleNodesAdd: handleYNodesAdd,
    handleNodesChange: handleYNodesChange,
    handleEdgesAdd: handleYEdgesAdd,
    handleEdgesChange: handleYEdgesChange,
  });

  const {
    deploymentChangeStatus,
    captureDeploymentFingerprint,
    recordDeployment,
  } = useDeploymentChanges({
    yDoc,
    yWorkflows,
    undoManager,
    deploymentVersion: currentProject?.deployment?.version,
  });

  const { allowedToDeploy, handleWorkflowDeployment } = useDeployment({
    currentNodes: nodes,
    yWorkflows,
    captureDeploymentFingerprint,
    recordDeployment,
  });

  const isReaderRestricted = !permissions.editWorkflow;

  const { isLocked, handleProjectLockChange } = useProjectLock({
    currentProject,
    yDoc,
  });

  const isReadOnly = isLocked || isReaderRestricted;

  const { sharingUrl, handleProjectShare, handleProjectShareOpen } =
    useProjectShare({ currentProject });

  const handleLayoutChange = useCallback(
    (algorithm: Algorithm, direction: Direction, applyToAll: boolean) => {
      handleYLayoutChange(algorithm, direction, applyToAll);
      // Defer fitView so React can flush the Yjs-driven node position updates first
      setTimeout(() => fitView(), 0);
    },
    [fitView, handleYLayoutChange],
  );

  const {
    customDebugRunWorkflowVariables,
    workflowVariableDefaults,
    refetchWorkflowVariables,
    handleDebugRunStart,
    handleFromSelectedNodeDebugRunStart,
    handleToSelectedNodeDebugRunStart,
    canDebugRunFromNode,
    handleDebugRunStop,
    handleResetDebugRunWorkflowVariables,
    handleDebugRunOpen,
    handleDebugRunShow,
    activeUsersDebugRuns,
  } = useDebugRun({
    rawWorkflows,
    yAwareness,
  });

  const { staleNodeIds } = useGraphStaleness({ yWorkflows, undoManager });
  const {
    schemaProbes,
    schemaProbeOutcomes,
    readerAttributeSuggestions,
    handleNodeParamsSaved,
    handleProbeComplete,
    handleProbeError,
  } = usePreviewSchema({
    rawWorkflows,
    openNodeId: openNode?.id,
    onPersistSchema: handleYNodeSchemaUpdate,
  });

  const handleBeforeDeleteNodes = useCallback(
    ({ nodes: nodesToDelete }: { nodes: Node[] }) => {
      return new Promise<boolean>((resolve) => {
        const deletingIds = new Set(nodesToDelete.map((node) => node.id));

        let totalInputRouters = 0;
        let totalOutputRouters = 0;
        let remainingInputRouters = 0;
        let remainingOutputRouters = 0;

        for (const node of nodes) {
          const officalName = node.data.officialName;
          if (officalName !== "Input Router" && officalName !== "Output Router")
            continue;
          const isDeleting = deletingIds.has(node.id);

          if (officalName === "Input Router") {
            totalInputRouters++;
            if (!isDeleting) remainingInputRouters++;
          } else if (officalName === "Output Router") {
            totalOutputRouters++;
            if (!isDeleting) remainingOutputRouters++;
          }
        }

        const isDeletingLastInputRouter =
          totalInputRouters > 0 && remainingInputRouters === 0;

        const isDeletingLastOutputRouter =
          totalOutputRouters > 0 && remainingOutputRouters === 0;

        if (isDeletingLastInputRouter || isDeletingLastOutputRouter) {
          deferredDeleteRef.current = { resolve };
          setShowBeforeDeleteDialog(true);
        } else {
          resolve(true);
        }
      });
    },
    [nodes],
  );

  const handleDeleteDialogClose = () => setShowBeforeDeleteDialog(false);
  const [showSearchPanel, setShowSearchPanel] = useState<boolean>(false);

  const {
    self,
    users,
    awarenessSelectionsMap,
    handlePointerDown,
    handleParamFieldFocus,
    handleWorkflowVarDialogOpen,
    handleWorkflowVarDialogClose,
    handleWorkflowVarFieldFocus,
    handleWorkflowVarEditStart,
    handleUserFocusedElement,
    setDraggingEdge,
    clearDraggingEdge,
  } = useAwarenessPresence({
    selectedNodeIds,
    openNode,
    yAwareness,
  });

  const handleOpenNode = useCallback(
    (nodeId?: string) => {
      setOpenNodeId((prev) =>
        !nodeId || prev === nodeId ? undefined : nodeId,
      );
      handleUserFocusedElement(!!nodeId);
    },
    [handleUserFocusedElement],
  );

  handleNodeSettingsClickRef.current = (
    _e: MouseEvent | undefined,
    nodeId: string,
  ) => {
    handleOpenNode(nodeId);
  };

  const handleShowSearchPanel = useCallback(
    (open: boolean) => {
      setShowSearchPanel(open);
      handleUserFocusedElement?.(open);
    },
    [setShowSearchPanel, handleUserFocusedElement],
  );

  useHotkeys(
    EDITOR_HOT_KEYS,
    (event, handler) => {
      const hasModifier = event.metaKey || event.ctrlKey;
      const hasShift = event.shiftKey;

      switch (handler.keys?.join("")) {
        case "s":
          if (hasModifier && !isSaving && !hasShift && !isReadOnly)
            handleProjectSnapshotSave?.();
          if (hasModifier && hasShift && !isReadOnly)
            handleYWorkflowAddFromSelection(nodes, edges);
          break;
        case "l":
          if (hasModifier && permissions.lockProject)
            handleProjectLockChange?.(!isLocked);
          break;
        case "k":
          if (hasModifier && !showSearchPanel) handleShowSearchPanel(true);
          if (hasModifier && showSearchPanel) handleShowSearchPanel(false);

          break;
        case "z":
          if (hasModifier && hasShift && !isReadOnly) handleYWorkflowRedo?.();
          if (hasModifier && !hasShift && !isReadOnly) handleYWorkflowUndo?.();
          break;
      }
    },
    { preventDefault: true },
  );

  const handleWorkflowRename = useCallback(
    (id: string, newName: string) => {
      handleYWorkflowRename(id, newName);
      setWorkflowsNames((prevNames) =>
        prevNames.map((w) => (w.id === id ? { ...w, name: newName } : w)),
      );
    },
    [handleYWorkflowRename, setWorkflowsNames],
  );

  const handleCurrentProjectExport = () => {
    if (yDoc && currentProject) {
      handleProjectExport({ yDoc, project: currentProject });
    }
  };

  const {
    nodePickerOpen,
    openNodePickerViaShortcut,
    handleNodePickerOpen,
    handleNodePickerClose,
  } = useUIState({ onUserFocusedElement: handleUserFocusedElement });

  const {
    spotlightUser,
    spotlightUserClientId,
    handleSpotlightUserSelect,
    handleSpotlightUserDeselect,
  } = useSpotlightUser({
    yAwareness,
    users,
    currentWorkflowId,
    openWorkflowIds,
    handleWorkflowOpen,
    handleWorkflowClose,
    getWorkflowLineage,
  });

  const handleNodesDisable = useCallback(
    (ns?: Node[]) => {
      const nodesToUpdate =
        ns
          ?.filter((n) => n.type !== "note")
          .map((n) => ({
            nodeId: n.id,
            type: n.type,
            isDisabled: !n.data?.isDisabled,
          })) ||
        nodes
          .filter((n) => n.selected && n.type !== "note")
          .map((n) => ({
            nodeId: n.id,
            type: n.type,
            isDisabled: !n.data?.isDisabled,
          }));

      handleYNodesDataUpdate(nodesToUpdate);
    },
    [nodes, handleYNodesDataUpdate],
  );

  const handlePaneClick = useCallback(
    (e: MouseEvent) => {
      e.preventDefault();
      handleSpotlightUserDeselect();
    },
    [handleSpotlightUserDeselect],
  );

  const handleConnectStart: OnConnectStart = useCallback(
    (_event, params) => {
      if (params.nodeId) {
        setDraggingEdge(params.nodeId, params.handleId, params.handleType);
      }
    },
    [setDraggingEdge],
  );

  const handleConnectEnd = useCallback(() => {
    clearDraggingEdge();
  }, [clearDraggingEdge]);

  return {
    currentWorkflowId,
    currentYWorkflow,
    openWorkflows,
    currentProject,
    self,
    users,
    nodes,
    edges,
    openNode,
    nodePickerOpen,
    allowedToDeploy,
    deploymentChangeStatus,
    canUndo,
    canRedo,
    isMainWorkflow,
    deferredDeleteRef,
    isSaving,
    isLocked,
    isReaderRestricted,
    showBeforeDeleteDialog,
    spotlightUserClientId,
    spotlightUser,
    activeUsersDebugRuns,
    rawWorkflows,
    customDebugRunWorkflowVariables,
    refetchWorkflowVariables,
    showSearchPanel,
    openNodePickerViaShortcut,
    workflowVariableDefaults,
    handleDebugRunOpen,
    handleDebugRunShow,
    handleWorkflowDeployment,
    sharingUrl,
    handleProjectShare,
    handleProjectShareOpen,
    handleCurrentProjectExport,
    handleWorkflowAdd: handleYWorkflowAdd,
    handleWorkflowChange: handleCurrentWorkflowIdChange,
    handleWorkflowRedo: handleYWorkflowRedo,
    handleWorkflowUndo: handleYWorkflowUndo,
    handleWorkflowAddFromSelection: handleYWorkflowAddFromSelection,
    handleWorkflowRename,
    handleWorkflowOpen,
    handleWorkflowClose,
    handleNodesAdd: handleYNodesAdd,
    handleNodesChange: handleYNodesChange,
    handleNodesDisable,
    handleNodesDataUpdate: handleYNodesDataUpdate,
    handleNodeSettings,
    handleNodePickerOpen,
    handleNodePickerClose,
    handleOpenNode,
    handleBeforeDeleteNodes,
    handleEdgesAdd: handleYEdgesAdd,
    handleEdgesChange: handleYEdgesChange,
    handleLayoutChange,
    handleDeleteDialogClose,
    handleDebugRunStart,
    handleFromSelectedNodeDebugRunStart,
    handleToSelectedNodeDebugRunStart,
    canDebugRunFromNode,
    handleDebugRunStop,
    handleResetDebugRunWorkflowVariables,
    schemaProbes,
    schemaProbeOutcomes,
    readerAttributeSuggestions,
    handleNodeParamsSaved,
    handleProbeComplete,
    handleProbeError,
    handleCopy,
    handleCut,
    handlePaste,
    handleProjectSnapshotSave,
    staleNodeIds,
    handleProjectLockChange,
    handleSpotlightUserSelect,
    handleSpotlightUserDeselect,
    handlePaneClick,
    selectedNodeIds,
    handleShowSearchPanel,
    handlePointerDown,
    handleConnectStart,
    handleConnectEnd,
    awarenessSelectionsMap,
    handleParamFieldFocus,
    handleUserFocusedElement,
    handleWorkflowVarDialogOpen,
    handleWorkflowVarDialogClose,
    handleWorkflowVarFieldFocus,
    handleWorkflowVarEditStart,
  };
};
