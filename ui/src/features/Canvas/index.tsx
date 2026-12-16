import type {
  SnapGrid,
  XYPosition,
  NodeChange,
  EdgeChange,
  OnConnectStart,
} from "@xyflow/react";
import {
  ReactFlow,
  Background,
  BackgroundVariant,
  SelectionMode,
} from "@xyflow/react";
import type { MouseEvent } from "react";
import { memo, useMemo } from "react";
import type { Doc } from "yjs";

import { useIsReadOnly } from "@flow/features/Editor/editorContext";
import { DEFAULT_GRID_SIZE } from "@flow/global-constants";
import {
  isValidConnection,
  CustomConnectionLine,
  createFullEdgeTypes,
  simpleEdgeTypes,
  connectionLineStyle,
} from "@flow/lib/reactFlow";
import createFullNodeTypes from "@flow/lib/reactFlow/nodeTypes";
import type { ActionNodeType, AwarenessUser, Edge, Node } from "@flow/types";

import { CanvasContextMenu } from "./components";
import Awareness from "./components/Awareness";
import useHooks, { defaultEdgeOptions } from "./hooks";

import "@xyflow/react/dist/style.css";

const snapGrid: SnapGrid = [DEFAULT_GRID_SIZE, DEFAULT_GRID_SIZE];

type Props = {
  className?: string;
  nodes: Node[];
  edges: Edge[];
  yDoc?: Doc | null;
  users?: Record<string, AwarenessUser>;
  currentWorkflowId?: string;
  isMainWorkflow: boolean;
  simpleEdges?: boolean;
  onWorkflowAdd?: (position?: XYPosition) => void;
  onWorkflowOpen?: (workflowId: string) => void;
  onWorkflowAddFromSelection?: (nodes: Node[], edges: Edge[]) => Promise<void>;
  onNodesAdd?: (newNode: Node[]) => void;
  onNodesChange?: (changes: NodeChange<Node>[]) => void;
  onBeforeDelete?: (args: { nodes: Node[] }) => Promise<boolean>;
  onNodeSettings?: (e: MouseEvent | undefined, nodeId: string) => void;
  onNodePickerOpen?: (
    position: XYPosition,
    nodeType?: ActionNodeType,
    isMainWorkflow?: boolean,
  ) => void;
  onNodesDisable?: (ns?: Node[] | undefined) => void;
  onEdgesAdd?: (newEdges: Edge[]) => void;
  onEdgesChange?: (changes: EdgeChange[]) => void;
  onCopy?: (node?: Node) => void;
  onCut?: (isCutByShortCut?: boolean, node?: Node) => void;
  onPaste?: () => void;
  onPaneClick?: (e: MouseEvent) => void;
  onDebugRunStartFromSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onDebugRunStartToSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onConnectStart?: OnConnectStart;
  onConnectEnd?: () => void;
  onPointerDown?: (e: MouseEvent) => void;
};

const Canvas: React.FC<Props> = ({
  className,
  nodes,
  edges,
  users,
  currentWorkflowId,
  isMainWorkflow,
  simpleEdges = false,
  onWorkflowAdd,
  onWorkflowOpen,
  onWorkflowAddFromSelection,
  onNodesAdd,
  onNodesChange,
  onBeforeDelete,
  onNodeSettings,
  onEdgesAdd,
  onEdgesChange,
  onNodePickerOpen,
  onCopy,
  onCut,
  onPaste,
  onNodesDisable,
  onPaneClick,
  onDebugRunStartFromSelectedNode,
  onDebugRunStartToSelectedNode,
  onConnectStart,
  onConnectEnd,
  onPointerDown,
}) => {
  const readonly = useIsReadOnly();
  const {
    handleNodesChange,
    handleNodesDeleteCleanup,
    handleNodeDragOver,
    handleNodeDragStop,
    handleNodeDrop,
    handleNodeSettings,
    handleEdgesChange,
    handleConnect,
    handleReconnect,
    handleNodeContextMenu,
    handleSelectionContextMenu,
    handlePaneContextMenu,
    handleCloseContextmenu,
    contextMenu,
    paneRef,
  } = useHooks({
    nodes,
    edges,
    isMainWorkflow,
    readonly,
    onWorkflowAdd,
    onNodesAdd,
    onNodesChange,
    onNodeSettings,
    onEdgesAdd,
    onEdgesChange,
    onNodePickerOpen,
    onCopy,
    onCut,
    onPaste,
    onNodesDisable,
  });

  // Create edge types with currentWorkflowId injected
  const fullEdgeTypes = useMemo(
    () => createFullEdgeTypes(currentWorkflowId),
    [currentWorkflowId],
  );

  const fullNodeTypes = useMemo(() => {
    return createFullNodeTypes(readonly);
  }, [readonly]);

  return (
    <ReactFlow
      className={`reactflow-wrapper ${className ?? ""}`}
      onPointerDown={onPointerDown}
      ref={paneRef}
      // Readonly props START
      nodesConnectable={!readonly}
      nodesDraggable={!readonly}
      nodesFocusable={!readonly}
      deleteKeyCode={readonly ? null : undefined}
      // elementsSelectable={!readonly}

      reconnectRadius={!readonly ? 10 : 0}
      // Readonly props END
      zIndexMode="manual" // Prevent xyflow from auto-elevating nodes and edges within Batch nodes, which would break the intended layering of Batch containers > edges > action nodes.
      minZoom={0.2}
      proOptions={{ hideAttribution: true }}
      nodeDragThreshold={2}
      snapToGrid
      snapGrid={snapGrid}
      selectionMode={SelectionMode["Partial"]}
      nodes={nodes}
      nodeTypes={fullNodeTypes}
      edges={edges}
      edgeTypes={simpleEdges ? simpleEdgeTypes : fullEdgeTypes}
      defaultEdgeOptions={defaultEdgeOptions}
      connectionLineComponent={CustomConnectionLine}
      connectionLineStyle={connectionLineStyle}
      isValidConnection={isValidConnection}
      onNodesChange={handleNodesChange}
      onEdgesChange={handleEdgesChange}
      onNodeDoubleClick={handleNodeSettings}
      onNodeDragStart={handleCloseContextmenu}
      onNodeDragStop={handleNodeDragStop}
      onNodesDelete={handleNodesDeleteCleanup}
      onNodeContextMenu={handleNodeContextMenu}
      onSelectionContextMenu={handleSelectionContextMenu}
      onPaneContextMenu={handlePaneContextMenu}
      onMoveStart={handleCloseContextmenu}
      onDrop={handleNodeDrop}
      onDragOver={handleNodeDragOver}
      onConnect={handleConnect}
      onReconnect={handleReconnect}
      onConnectStart={onConnectStart}
      onConnectEnd={onConnectEnd}
      onBeforeDelete={onBeforeDelete}
      onPaneClick={onPaneClick}>
      <Background
        className="bg-background dark:bg-background"
        variant={BackgroundVariant["Dots"]}
        gap={DEFAULT_GRID_SIZE}
        color="rgba(63, 63, 70, 1)"
      />
      {users && currentWorkflowId && (
        <Awareness users={users} currentWorkflowId={currentWorkflowId} />
      )}
      {contextMenu && (
        <CanvasContextMenu
          data={contextMenu.data}
          edges={edges}
          allNodes={nodes}
          isMainWorkflow={isMainWorkflow}
          contextMenu={contextMenu}
          onBeforeDelete={onBeforeDelete}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          onWorkflowOpen={onWorkflowOpen}
          onWorkflowAddFromSelection={onWorkflowAddFromSelection}
          onNodeSettings={onNodeSettings}
          onNodesDeleteCleanup={handleNodesDeleteCleanup}
          onCopy={onCopy}
          onCut={onCut}
          onPaste={onPaste}
          onClose={handleCloseContextmenu}
          onNodesDisable={onNodesDisable}
          onDebugRunStartFromSelectedNode={onDebugRunStartFromSelectedNode}
          onDebugRunStartToSelectedNode={onDebugRunStartToSelectedNode}
        />
      )}
    </ReactFlow>
  );
};

export default memo(Canvas);
