import type { Edge, EdgeChange, NodeChange, XYPosition } from "@xyflow/react";
import { memo, useCallback } from "react";
import type { Doc } from "yjs";

import {
  useEditorContext,
  useIsReadOnly,
} from "@flow/features/Editor/editorContext";
import type { DeploymentChangeStatus } from "@flow/hooks/useDeploymentChanges";
import { usePermissions } from "@flow/lib/permissions";
import type { OpenWorkflow } from "@flow/lib/yjs/useWorkflowTabs";
import type {
  ActionNodeType,
  Algorithm,
  AnyWorkflowVariable,
  AwarenessUser,
  Deployment,
  Direction,
  Node,
  Project,
  Workflow,
} from "@flow/types";

import {
  ActionBar,
  DebugActionBar,
  DebugRunSummary,
  CanvasActionBar,
  Toolbox,
  ActionPickerDialog,
  LayoutSubToolbar,
  DebugPanel,
  Homebar,
  VersionDialog,
  SearchActionBar,
  LockedBadge,
} from "./components";
import useHooks from "./hooks";
import useToolbarPlacement from "./useToolbarPlacement";

type OverlayUIProps = {
  nodePickerOpen?: {
    position: XYPosition;
    nodeType: ActionNodeType;
  };
  selectedNodeIds: string[];
  nodes: Node[];
  edges?: Edge[];
  canUndo: boolean;
  canRedo: boolean;
  isMainWorkflow: boolean;
  rawWorkflows: Workflow[];
  project?: Project;
  yDoc: Doc | null;
  openWorkflows: OpenWorkflow[];
  currentWorkflowId: string;
  customDebugRunWorkflowVariables?: AnyWorkflowVariable[];
  workflowVariableDefaults?: AnyWorkflowVariable[];
  openNodePickerViaShortcut: boolean;
  refetchWorkflowVariables: () => void;
  onNodesAdd: (nodes: Node[]) => void;
  onNodesChange?: (changes: NodeChange<Node>[]) => void;
  onWorkflowAdd?: (position?: XYPosition) => Promise<void>;
  onNodePickerOpen?: (
    position: XYPosition,
    nodeType?: ActionNodeType,
    isMainWorkflow?: boolean,
  ) => void;
  onNodePickerClose: () => void;
  onEdgesAdd?: (edges: Edge[]) => void;
  onEdgesChange?: (changes: EdgeChange[]) => void;
  onWorkflowUndo: () => void;
  onWorkflowRedo: () => void;
  onLayoutChange: (
    algorithm: Algorithm,
    direction: Direction,
    applyToAll: boolean,
  ) => void;
  self: AwarenessUser;
  users: Record<string, AwarenessUser>;
  spotlightUserClientId: number | null;
  allowedToDeploy: boolean;
  deploymentChangeStatus?: DeploymentChangeStatus;
  isSaving: boolean;
  onWorkflowClose: (workflowId: string) => void;
  onWorkflowOpen: (workflowId: string) => void;
  onWorkflowChange: (workflowId?: string) => void;
  onWorkflowDeployment: (
    description: string,
    deploymentId?: string,
  ) => Promise<Deployment | undefined>;
  onProjectExport: () => void;
  sharingUrl?: string;
  onProjectShare: (share: boolean) => void;
  onProjectShareOpen: () => void;
  onDebugRunStart: () => Promise<void>;
  onDebugRunStartFromSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onDebugRunStartToSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onDebugRunStop: () => Promise<void>;
  onResetDebugRunWorkflowVariables: () => void;
  onDebugRunOpen?: (jobId: string, userName?: string) => Promise<void>;
  onDebugRunShow?: (jobId: string | undefined) => Promise<void>;
  onProjectSnapshotSave: () => Promise<void>;
  onProjectLockChange: (lock: boolean) => void;
  onSpotlightUserSelect: (clientId: number) => void;
  onSpotlightUserDeselect: () => void;
  activeUsersDebugRuns?: AwarenessUser[];
  children?: React.ReactNode;
  showSearchPanel: boolean;
  onShowSearchPanel: (open: boolean) => void;
  onUserFocusedElement?: (isOpen: boolean) => void;
};

const OverlayUI: React.FC<OverlayUIProps> = ({
  nodePickerOpen,
  selectedNodeIds,
  nodes,
  edges,
  canUndo,
  canRedo,
  isMainWorkflow,
  rawWorkflows,
  yDoc,
  project,
  allowedToDeploy,
  deploymentChangeStatus,
  isSaving,
  self,
  users,
  spotlightUserClientId,
  openWorkflows,
  currentWorkflowId,
  customDebugRunWorkflowVariables,
  workflowVariableDefaults,
  openNodePickerViaShortcut,
  refetchWorkflowVariables,
  onNodesAdd,
  onNodesChange,
  onWorkflowAdd,
  onNodePickerOpen,
  onNodePickerClose,
  onEdgesAdd,
  onEdgesChange,
  onWorkflowUndo,
  onWorkflowRedo,
  onWorkflowChange,
  onWorkflowOpen,
  onWorkflowClose,
  onLayoutChange,
  onWorkflowDeployment,
  sharingUrl,
  onProjectExport,
  onProjectShare,
  onProjectShareOpen,
  onDebugRunStart,
  onDebugRunStartFromSelectedNode,
  onDebugRunStartToSelectedNode,
  onDebugRunStop,
  onResetDebugRunWorkflowVariables,
  onDebugRunOpen,
  onDebugRunShow,
  onProjectSnapshotSave,
  onProjectLockChange,
  onSpotlightUserSelect,
  onSpotlightUserDeselect,
  children: canvas,
  activeUsersDebugRuns,
  showSearchPanel,
  onShowSearchPanel,
  onUserFocusedElement,
}) => {
  const { isReaderRestricted } = useEditorContext();
  const permissions = usePermissions();
  const isReadOnly = useIsReadOnly();
  const { showDialog, handleDialogOpen, handleDialogClose } = useHooks({
    onUserFocusedElement,
  });
  const {
    containerRef,
    homebarRef,
    toolbarRef,
    actionBarRef,
    toolbarOrientation,
  } = useToolbarPlacement();
  const isToolbarVertical = toolbarOrientation === "vertical";

  const handleLayoutOptionsToggle = useCallback(() => {
    if (showDialog === "layout") {
      handleDialogClose();
      return;
    } else {
      handleDialogOpen("layout");
    }
  }, [showDialog, handleDialogOpen, handleDialogClose]);

  const layoutPanel = showDialog === "layout" && !isReadOnly && (
    <LayoutSubToolbar
      Ydoc={yDoc}
      onLayoutChange={onLayoutChange}
      onClose={handleDialogClose}
    />
  );

  const toolbar = (
    <div
      ref={toolbarRef}
      data-orientation={toolbarOrientation}
      className="pointer-events-auto">
      <Toolbox
        canUndo={canUndo}
        canRedo={canRedo}
        isMainWorkflow={isMainWorkflow}
        orientation={toolbarOrientation}
        showLayoutOptions={showDialog === "layout"}
        layoutPanel={isToolbarVertical ? layoutPanel : undefined}
        onLayoutChange={handleLayoutOptionsToggle}
        onNodesAdd={onNodesAdd}
        onWorkflowAdd={onWorkflowAdd}
        onNodePickerOpen={onNodePickerOpen}
        onRedo={onWorkflowRedo}
        onUndo={onWorkflowUndo}
      />
    </div>
  );

  const lockedBadge = isReadOnly && (
    <div className="pointer-events-auto z-10">
      <LockedBadge
        reason={isReaderRestricted ? "reader" : "locked"}
        onUnlock={
          permissions.lockProject ? () => onProjectLockChange(false) : undefined
        }
      />
    </div>
  );

  return (
    <>
      <div
        ref={containerRef}
        className={`relative flex flex-1 flex-col border ${isMainWorkflow ? "border-transparent" : "border-node-subworkflow"}`}>
        {/* {devMode && <DevTools />} */}
        {canvas}
        {!isToolbarVertical && (
          <div
            id="top-middle"
            className="pointer-events-none absolute inset-x-0 top-2 flex shrink-0 justify-center">
            <div className="flex flex-col items-center gap-2">
              {toolbar}
              {layoutPanel && (
                <div className="pointer-events-auto z-10">{layoutPanel}</div>
              )}
              {lockedBadge}
            </div>
          </div>
        )}
        <div
          id="left-top"
          className="pointer-events-none absolute top-2 left-2 flex flex-col items-start gap-2">
          <div ref={homebarRef} className="pointer-events-auto">
            <Homebar
              isMainWorkflow={isMainWorkflow}
              self={self}
              users={users}
              spotlightUserClientId={spotlightUserClientId}
              currentWorkflowId={currentWorkflowId}
              openWorkflows={openWorkflows}
              onWorkflowChange={onWorkflowChange}
              onWorkflowClose={onWorkflowClose}
              onSpotlightUserSelect={onSpotlightUserSelect}
              onSpotlightUserDeselect={onSpotlightUserDeselect}
              onUserFocusedElement={onUserFocusedElement}
            />
          </div>
          {isToolbarVertical && toolbar}
          {isToolbarVertical && lockedBadge}
        </div>
        <div
          id="right-top"
          ref={actionBarRef}
          className="pointer-events-none absolute top-2 right-2 flex flex-col items-start gap-1 *:pointer-events-auto">
          <div
            className={`flex h-[42px] items-center justify-center gap-2 self-end rounded-xl border border-border bg-secondary/70 p-1 shadow-md shadow-[black]/10 backdrop-blur-xs select-none dark:border-primary dark:shadow-secondary ${!isMainWorkflow ? "border-node-subworkflow" : ""}`}>
            <DebugActionBar
              activeUsersDebugRuns={activeUsersDebugRuns}
              selectedNodeIds={selectedNodeIds}
              edges={edges}
              isSaving={isSaving}
              onDebugRunOpen={onDebugRunOpen}
              onDebugRunShow={onDebugRunShow}
              onDebugRunStart={onDebugRunStart}
              onDebugRunStartFromSelectedNode={onDebugRunStartFromSelectedNode}
              onDebugRunStartToSelectedNode={onDebugRunStartToSelectedNode}
              onDebugRunStop={onDebugRunStop}
              onResetDebugRunWorkflowVariables={
                onResetDebugRunWorkflowVariables
              }
              customDebugRunWorkflowVariables={customDebugRunWorkflowVariables}
              workflowVariableDefaults={workflowVariableDefaults}
              onUserFocusedElement={onUserFocusedElement}
              refetchWorkflowVariables={refetchWorkflowVariables}
            />
            <div className="h-4/5 border-r" />
            <ActionBar
              allowedToDeploy={allowedToDeploy}
              deploymentChangeStatus={deploymentChangeStatus}
              isSaving={isSaving}
              showDialog={showDialog}
              onDialogOpen={handleDialogOpen}
              onDialogClose={handleDialogClose}
              sharingUrl={sharingUrl}
              onProjectShare={onProjectShare}
              onProjectShareOpen={onProjectShareOpen}
              onProjectExport={onProjectExport}
              onWorkflowDeployment={onWorkflowDeployment}
              onProjectLockChange={onProjectLockChange}
              onProjectSnapshotSave={onProjectSnapshotSave}
            />
          </div>
          {/* Takes the action bar's width without widening the column. */}
          <DebugRunSummary
            className="w-0 min-w-full"
            workflowVariableDefaults={workflowVariableDefaults}
          />
        </div>
        {showDialog === "version" && (
          <VersionDialog
            project={project}
            yDoc={yDoc}
            onDialogClose={handleDialogClose}
          />
        )}
        <div
          id="left-bottom-search-bar"
          className="pointer-events-none absolute bottom-2 left-2">
          <div className="pointer-events-auto">
            <SearchActionBar
              rawWorkflows={rawWorkflows}
              currentWorkflowId={currentWorkflowId}
              onWorkflowOpen={onWorkflowOpen}
              onNodesChange={onNodesChange}
              showSearchPanel={showSearchPanel}
              onShowSearchPanel={onShowSearchPanel}
            />
          </div>
        </div>
        <div id="middle-bottom-debug-panel">
          <DebugPanel />
        </div>
        <div
          id="right-bottom-canvas-action-bar"
          className="pointer-events-none absolute right-2 bottom-2 z-10">
          <div className="pointer-events-auto">
            <CanvasActionBar />
          </div>
        </div>
      </div>
      {nodePickerOpen && (
        <ActionPickerDialog
          openedActionType={nodePickerOpen}
          isMainWorkflow={isMainWorkflow}
          nodes={nodes}
          selectedNodeIds={selectedNodeIds}
          edges={edges}
          openNodePickerViaShortcut={openNodePickerViaShortcut}
          onNodesAdd={onNodesAdd}
          onEdgesAdd={onEdgesAdd}
          onEdgesChange={onEdgesChange}
          onClose={onNodePickerClose}
        />
      )}
    </>
  );
};

export default memo(OverlayUI);
