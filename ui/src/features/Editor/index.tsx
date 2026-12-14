import { useMemo } from "react";
import type { Awareness } from "y-protocols/awareness";
import type { Doc, Map as YMap, UndoManager as YUndoManager } from "yjs";

import Canvas from "@flow/features/Canvas";
import useDebugDiagnosticNodes from "@flow/hooks/useDebugDiagnosticNodes";
import useWorkflowNodeIds from "@flow/hooks/useWorkflowNodeIds";
import type { YWorkflow } from "@flow/lib/yjs/types";

import { OverlayUI, ParamsDialog, NodeDeletionDialog } from "./components";
import type { EditorContextType } from "./editorContext";
import { EditorProvider } from "./editorContext";
import useHooks from "./hooks";
import useNodeNavigation from "./useNodeNavigation";
import PreviewSchemaMonitors from "./usePreviewSchema/PreviewSchemaMonitors";

type Props = {
  yWorkflows: YMap<YWorkflow>;
  undoManager: YUndoManager | null;
  undoTrackerActionWrapper: (
    callback: () => void,
    originPrepend?: string,
  ) => void;
  yDoc: Doc | null;
  yAwareness: Awareness;
};

export default function Editor({
  yWorkflows,
  undoManager,
  undoTrackerActionWrapper,
  yDoc,
  yAwareness,
}: Props) {
  const {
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
    canUndo,
    canRedo,
    allowedToDeploy,
    deploymentChangeStatus,
    isMainWorkflow,
    deferredDeleteRef,
    showBeforeDeleteDialog,
    isSaving,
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
    handleWorkflowAdd,
    handleWorkflowDeployment,
    sharingUrl,
    handleProjectShare,
    handleProjectShareOpen,
    handleCurrentProjectExport,
    handleWorkflowOpen,
    handleWorkflowClose,
    handleWorkflowChange,
    handleNodesAdd,
    handleNodesChange,
    handleBeforeDeleteNodes,
    handleDeleteDialogClose,
    handleNodesDataUpdate,
    handleNodeSettings,
    handleOpenNode,
    handleNodePickerOpen,
    handleNodePickerClose,
    handleEdgesAdd,
    handleEdgesChange,
    handleWorkflowRedo,
    handleWorkflowUndo,
    handleWorkflowRename,
    handleWorkflowAddFromSelection,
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
    handleLayoutChange,
    handleCopy,
    handleCut,
    handlePaste,
    handleProjectSnapshotSave,
    isLocked,
    isReaderRestricted,
    handleProjectLockChange,
    handleSpotlightUserSelect,
    handleSpotlightUserDeselect,
    handleNodesDisable,
    handlePaneClick,
    handlePointerDown,
    handleConnectStart,
    handleConnectEnd,
    handleParamFieldFocus,
    handleWorkflowVarDialogOpen,
    handleWorkflowVarDialogClose,
    handleWorkflowVarFieldFocus,
    handleWorkflowVarEditStart,
    handleUserFocusedElement,
    awarenessSelectionsMap,
    handleShowSearchPanel,
    selectedNodeIds,
    staleNodeIds,
  } = useHooks({
    yDoc,
    yWorkflows,
    yAwareness,
    undoManager,
    undoTrackerActionWrapper,
  });

  const workflowNodeIds = useWorkflowNodeIds(yWorkflows);
  const diagnosticSeverityByNodeId = useDebugDiagnosticNodes(workflowNodeIds);

  const handleNodeNavigate = useNodeNavigation({
    rawWorkflows,
    currentWorkflowId,
    onWorkflowOpen: handleWorkflowOpen,
    onNodesChange: handleNodesChange,
  });

  // Kept apart from the context below so it keeps its identity when anything
  // else there changes: the Workflow Variables dialog builds its table columns
  // from it, and new columns remount the cells, taking focus out of an input.
  const workflowVarAwareness = useMemo(
    () => ({
      onDialogOpen: handleWorkflowVarDialogOpen,
      onDialogClose: handleWorkflowVarDialogClose,
      onFieldFocus: handleWorkflowVarFieldFocus,
      onEditStart: handleWorkflowVarEditStart,
    }),
    [
      handleWorkflowVarDialogOpen,
      handleWorkflowVarDialogClose,
      handleWorkflowVarFieldFocus,
      handleWorkflowVarEditStart,
    ],
  );

  const editorContext = useMemo(
    (): EditorContextType => ({
      isLocked,
      isReaderRestricted,
      canViewIntermediateData: true,
      onNodesChange: handleNodesChange,
      onNodeSettings: handleNodeSettings,
      currentYWorkflow,
      undoTrackerActionWrapper,
      awarenessSelectionsMap,
      yDoc,
      yAwareness,
      workflowVarAwareness,
      staleNodeIds,
      workflowNodeIds,
      diagnosticSeverityByNodeId,
      onNodeNavigate: handleNodeNavigate,
      canDebugRunFromNode,
      schemaProbeOutcomes,
    }),
    [
      isLocked,
      isReaderRestricted,
      handleNodesChange,
      handleNodeSettings,
      currentYWorkflow,
      undoTrackerActionWrapper,
      awarenessSelectionsMap,
      yDoc,
      yAwareness,
      workflowVarAwareness,
      staleNodeIds,
      workflowNodeIds,
      diagnosticSeverityByNodeId,
      handleNodeNavigate,
      canDebugRunFromNode,
      schemaProbeOutcomes,
    ],
  );

  return (
    <div className="flex h-screen flex-col">
      <EditorProvider value={editorContext}>
        <div
          className={`flex flex-1 flex-col ${spotlightUser ? "border" : ""}`}
          style={{ borderColor: spotlightUser?.color || "" }}>
          <OverlayUI
            nodePickerOpen={nodePickerOpen}
            selectedNodeIds={selectedNodeIds}
            nodes={nodes}
            edges={edges}
            project={currentProject}
            yDoc={yDoc}
            self={self}
            users={users}
            spotlightUserClientId={spotlightUserClientId}
            isSaving={isSaving}
            allowedToDeploy={allowedToDeploy}
            deploymentChangeStatus={deploymentChangeStatus}
            canUndo={canUndo}
            canRedo={canRedo}
            isMainWorkflow={isMainWorkflow}
            rawWorkflows={rawWorkflows}
            openWorkflows={openWorkflows}
            currentWorkflowId={currentWorkflowId}
            customDebugRunWorkflowVariables={customDebugRunWorkflowVariables}
            workflowVariableDefaults={workflowVariableDefaults}
            openNodePickerViaShortcut={openNodePickerViaShortcut}
            refetchWorkflowVariables={refetchWorkflowVariables}
            onWorkflowChange={handleWorkflowChange}
            onWorkflowOpen={handleWorkflowOpen}
            onWorkflowClose={handleWorkflowClose}
            onNodesAdd={handleNodesAdd}
            onNodesChange={handleNodesChange}
            onWorkflowAdd={handleWorkflowAdd}
            onNodePickerOpen={handleNodePickerOpen}
            onNodePickerClose={handleNodePickerClose}
            onEdgesAdd={handleEdgesAdd}
            onEdgesChange={handleEdgesChange}
            onWorkflowRedo={handleWorkflowRedo}
            onWorkflowUndo={handleWorkflowUndo}
            sharingUrl={sharingUrl}
            onProjectShare={handleProjectShare}
            onProjectShareOpen={handleProjectShareOpen}
            onProjectExport={handleCurrentProjectExport}
            onWorkflowDeployment={handleWorkflowDeployment}
            onDebugRunStart={handleDebugRunStart}
            onDebugRunStartFromSelectedNode={
              handleFromSelectedNodeDebugRunStart
            }
            onDebugRunStartToSelectedNode={handleToSelectedNodeDebugRunStart}
            onDebugRunStop={handleDebugRunStop}
            onResetDebugRunWorkflowVariables={
              handleResetDebugRunWorkflowVariables
            }
            onProjectSnapshotSave={handleProjectSnapshotSave}
            onProjectLockChange={handleProjectLockChange}
            onSpotlightUserSelect={handleSpotlightUserSelect}
            onSpotlightUserDeselect={handleSpotlightUserDeselect}
            onLayoutChange={handleLayoutChange}
            onDebugRunOpen={handleDebugRunOpen}
            onDebugRunShow={handleDebugRunShow}
            activeUsersDebugRuns={activeUsersDebugRuns}
            showSearchPanel={showSearchPanel}
            onShowSearchPanel={handleShowSearchPanel}
            onUserFocusedElement={handleUserFocusedElement}>
            <Canvas
              nodes={nodes}
              edges={edges}
              yDoc={yDoc}
              users={users}
              currentWorkflowId={currentWorkflowId}
              isMainWorkflow={isMainWorkflow}
              onWorkflowAdd={handleWorkflowAdd}
              onWorkflowOpen={handleWorkflowOpen}
              onWorkflowAddFromSelection={handleWorkflowAddFromSelection}
              onNodesAdd={handleNodesAdd}
              onBeforeDelete={handleBeforeDeleteNodes}
              onNodesChange={handleNodesChange}
              onNodeSettings={handleNodeSettings}
              onNodePickerOpen={handleNodePickerOpen}
              onEdgesAdd={handleEdgesAdd}
              onEdgesChange={handleEdgesChange}
              onCopy={handleCopy}
              onCut={handleCut}
              onPaste={handlePaste}
              onNodesDisable={handleNodesDisable}
              onPaneClick={handlePaneClick}
              onDebugRunStartFromSelectedNode={
                handleFromSelectedNodeDebugRunStart
              }
              onDebugRunStartToSelectedNode={handleToSelectedNodeDebugRunStart}
              onConnectStart={handleConnectStart}
              onConnectEnd={handleConnectEnd}
              onPointerDown={handlePointerDown}
            />
          </OverlayUI>

          {openNode && (
            <ParamsDialog
              yDoc={yDoc}
              users={users}
              openNode={openNode}
              onOpenNode={handleOpenNode}
              onDataSubmit={handleNodesDataUpdate}
              onNodeParamsSaved={handleNodeParamsSaved}
              attributeSuggestions={readerAttributeSuggestions}
              onWorkflowRename={handleWorkflowRename}
              onParamFieldFocus={handleParamFieldFocus}
            />
          )}
          <PreviewSchemaMonitors
            probes={schemaProbes}
            onComplete={handleProbeComplete}
            onError={handleProbeError}
          />
          {showBeforeDeleteDialog && (
            <NodeDeletionDialog
              showBeforeDeleteDialog={showBeforeDeleteDialog}
              deferredDeleteRef={deferredDeleteRef}
              onDialogClose={handleDeleteDialogClose}
            />
          )}
        </div>
      </EditorProvider>
    </div>
  );
}
