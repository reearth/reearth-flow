import {
  ArrowRightIcon,
  BroomIcon,
  CaretDownIcon,
  CircleIcon,
  CopyIcon,
  PlayIcon,
  StopIcon,
  WarningCircleIcon,
} from "@phosphor-icons/react";
import { getConnectedEdges, useReactFlow } from "@xyflow/react";
import { memo, useState } from "react";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  IconButton,
  Popover,
  PopoverContent,
  PopoverTrigger,
  PresenceAvatar,
} from "@flow/components";
import ConfirmationDialog from "@flow/features/ConfirmationDialog";
import { useEditorContext } from "@flow/features/Editor/editorContext";
import { useToast } from "@flow/features/NotificationSystem/useToast";
import { useSubscription } from "@flow/lib/gql/subscriptions/useSubscription";
import { useT } from "@flow/lib/i18n";
import { useDebugRunJob } from "@flow/lib/indexedDB";
import { usePermissions } from "@flow/lib/permissions";
import type { JobState } from "@flow/stores";
import { useCurrentProject } from "@flow/stores";
import type {
  AnyWorkflowVariable,
  AwarenessUser,
  Edge,
  Job,
  JobStatus,
  Node,
} from "@flow/types";
import { getJobStatusLabel } from "@flow/utils";
import { copyToClipboard } from "@flow/utils/copyToClipboard";

import {
  DebugRunsPopover,
  DebugRunTimer,
  DebugStartPopover,
  DebugStopPopover,
  DebugWorkflowVariablesDialog,
} from "./components";
import type { DebugRunRunner } from "./components/debugRunRows";
import { statusDotClass } from "./components/statusDotClass";
import useHooks from "./hooks";

const tooltipOffset = 6;

type Props = {
  activeUsersDebugRuns?: AwarenessUser[];
  selectedNodeIds: string[];
  edges?: Edge[];
  isSaving: boolean;
  onDebugRunOpen?: (jobId: string, userName?: string) => Promise<void>;
  onDebugRunShow?: (jobId: string | undefined) => Promise<void>;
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
  customDebugRunWorkflowVariables?: AnyWorkflowVariable[];
  workflowVariableDefaults?: AnyWorkflowVariable[];
  refetchWorkflowVariables: () => void;
  onUserFocusedElement?: (isOpen: boolean) => void;
};

const DebugActionBar: React.FC<Props> = ({
  activeUsersDebugRuns,
  selectedNodeIds,
  edges,
  isSaving,
  customDebugRunWorkflowVariables,
  workflowVariableDefaults,
  onDebugRunOpen,
  onDebugRunShow,
  onDebugRunStart,
  onDebugRunStartFromSelectedNode,
  onDebugRunStartToSelectedNode,
  onDebugRunStop,
  onResetDebugRunWorkflowVariables,
  onUserFocusedElement,
  refetchWorkflowVariables,
}) => {
  const t = useT();
  const permissions = usePermissions();
  const [showClearConfirm, setShowClearConfirm] = useState(false);
  const {
    showOverlayElement,
    debugRunStarted,
    jobStatus,
    debugJob,
    shownRunRunner,
    isShowingOwnRun,
    handleDebugRunStart,
    handleDebugRunStop,
    handleShowDebugStartPopover,
    handleShowDebugStopPopover,
    handleShowDebugActiveRunsPopover,
    handleShowDebugWorkflowVariablesDialog,
    handlePopoverClose,
    handleDebugRunReset,
  } = useHooks({
    activeUsersDebugRuns,
    onDebugRunStart,
    onDebugRunStop,
    onResetDebugRunWorkflowVariables,
    onUserFocusedElement,
    refetchWorkflowVariables,
    customDebugRunWorkflowVariables,
  });
  return (
    <div className="flex items-center gap-2 align-middle">
      <StartButton
        runDisabled={!permissions.runDebug}
        debugRunStarted={debugRunStarted}
        debugRunJob={debugJob}
        debugRunStatus={jobStatus}
        shownRunRunner={shownRunRunner}
        selectedNodeIds={selectedNodeIds}
        edges={edges}
        isSaving={isSaving}
        onShowDebugStartPopover={handleShowDebugStartPopover}
        onShowDebugWorkflowVariablesDialog={
          handleShowDebugWorkflowVariablesDialog
        }
        showPopover={showOverlayElement}
        onPopoverClose={handlePopoverClose}
        onDebugRunStart={handleDebugRunStart}
        onDebugRunStartFromSelectedNode={onDebugRunStartFromSelectedNode}
        onDebugRunStartToSelectedNode={onDebugRunStartToSelectedNode}
      />
      <StopButton
        stopDisabled={!permissions.cancelJob}
        jobStatus={jobStatus}
        onShowDebugStopPopover={handleShowDebugStopPopover}
        showPopover={showOverlayElement}
        onPopoverClose={handlePopoverClose}
        onDebugRunStop={handleDebugRunStop}
      />
      <IconButton
        className="shrink-0"
        tooltipText={t("Clear debug run and results")}
        aria-label={t("Clear debug run and results")}
        tooltipOffset={tooltipOffset}
        disabled={
          !debugJob ||
          !jobStatus ||
          jobStatus === "running" ||
          jobStatus === "queued"
        }
        icon={<BroomIcon weight="thin" size={18} />}
        onClick={() => setShowClearConfirm(true)}
      />
      <ConfirmationDialog
        title={isShowingOwnRun ? t("Clear debug run?") : t("Close this run?")}
        description={
          isShowingOwnRun
            ? t(
                "This removes the debug run's results and intermediate data from the canvas, and resets debug run variable values to their defaults. To see the results again you will need to run the workflow again.",
              )
            : t(
                "This removes the run's results from the canvas and shows your own run again. You can open it again from Debug Runs.",
              )
        }
        confirmLabel={isShowingOwnRun ? t("Clear") : t("Close")}
        isOpen={showClearConfirm}
        onClose={() => setShowClearConfirm(false)}
        onConfirm={async () => {
          setShowClearConfirm(false);
          await handleDebugRunReset();
        }}
      />
      <DebugRunsPopover
        activeUsersDebugRuns={activeUsersDebugRuns}
        showPopover={showOverlayElement}
        onDebugRunOpen={onDebugRunOpen}
        onDebugRunShow={onDebugRunShow}
        onShowDebugRunsPopover={handleShowDebugActiveRunsPopover}
        onPopoverClose={handlePopoverClose}
      />
      {showOverlayElement === "debugWorkflowVariables" && (
        <DebugWorkflowVariablesDialog
          debugRunWorkflowVariables={customDebugRunWorkflowVariables}
          workflowVariableDefaults={workflowVariableDefaults}
          onDebugRunStart={onDebugRunStart}
          onDialogClose={handlePopoverClose}
        />
      )}
    </div>
  );
};

export default memo(DebugActionBar);

const StartButton: React.FC<{
  runDisabled: boolean;
  debugRunStarted: boolean;
  debugRunJob?: Job;
  debugRunStatus?: JobStatus;
  shownRunRunner?: DebugRunRunner;
  selectedNodeIds: string[];
  edges?: Edge[];
  isSaving: boolean;
  showPopover: string | undefined;
  onShowDebugStartPopover: () => void;
  onShowDebugWorkflowVariablesDialog: () => void;
  onDebugRunStart: () => Promise<void>;
  onDebugRunStartFromSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onDebugRunStartToSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onPopoverClose: () => void;
}> = ({
  runDisabled,
  debugRunStarted,
  debugRunJob,
  debugRunStatus,
  shownRunRunner,
  selectedNodeIds,
  edges,
  isSaving,
  showPopover,
  onDebugRunStart,
  onDebugRunStartFromSelectedNode,
  onDebugRunStartToSelectedNode,
  onShowDebugStartPopover,
  onPopoverClose,
}) => {
  const t = useT();
  const [currentProject] = useCurrentProject();

  const { debugJob } = useDebugRunJob(currentProject?.id);

  const { data: jobStatus } = useSubscription(
    "GetSubscribedJobStatus",
    debugJob?.jobId,
    !debugJob,
  );

  const isRunStale =
    !!debugJob?.isRunStale && jobStatus !== "running" && jobStatus !== "queued";

  return (
    <div>
      <Popover
        open={showPopover === "debugStart"}
        onOpenChange={(open) => {
          if (!open) onPopoverClose();
        }}>
        <PopoverTrigger
          nativeButton={false}
          render={
            <div className="group flex gap-1 rounded-md transition-all duration-300 ease-in-out">
              <IconButton
                className={`min-w-9 group-hover:bg-accent ${
                  debugRunStarted || jobStatus
                    ? `h-8 w-full rounded-lg pr-1 pl-2 dark:bg-primary/50 ${jobStatus === "running" || jobStatus === "queued" ? "cursor-pointer" : ""}`
                    : "w-9"
                }`}
                disabled={
                  runDisabled ||
                  isSaving ||
                  debugRunStarted ||
                  jobStatus === "running" ||
                  jobStatus === "queued"
                }
                tooltipText={
                  isRunStale
                    ? t("Debug Cache is Stale")
                    : jobStatus
                      ? shownRunRunner
                        ? t("{{status}}: showing {{userName}}'s run", {
                            status: getJobStatusLabel(jobStatus, t),
                            userName: shownRunRunner.name,
                          })
                        : getJobStatusLabel(jobStatus, t)
                      : t("Start debug run of workflow")
                }
                tooltipOffset={tooltipOffset}
                delayDuration={200}
                icon={
                  debugRunStarted || jobStatus ? (
                    <div className="flex items-center gap-2">
                      {shownRunRunner && (
                        <PresenceAvatar
                          user={{
                            userName: shownRunRunner.name || "?",
                            photoURL: shownRunRunner.photoURL,
                            color: shownRunRunner.color ?? "",
                          }}
                        />
                      )}
                      <div className="relative">
                        {isRunStale ? (
                          <WarningCircleIcon className="size-4 text-warning" />
                        ) : (
                          <div
                            className={`${statusDotClass(jobStatus)} size-3 rounded-full`}
                          />
                        )}
                      </div>
                      <DebugRunTimer
                        key={debugRunJob?.startedAt}
                        startedAt={debugRunJob?.startedAt}
                        completedAt={debugRunJob?.completedAt}
                        jobStatus={debugRunStatus}
                      />
                      <PlayIcon weight="thin" size={18} />
                    </div>
                  ) : (
                    <PlayIcon weight="thin" size={18} />
                  )
                }
                onClick={onShowDebugStartPopover}
              />
              <DebugRunDropDownMenu
                runDisabled={runDisabled}
                debugRunStarted={debugRunStarted}
                selectedNodeIds={selectedNodeIds}
                edges={edges}
                isSaving={isSaving}
                jobStatus={jobStatus}
                debugJob={debugJob}
                showPopover={showPopover}
                onShowDebugStartPopover={onShowDebugStartPopover}
                onDebugRunStartFromSelectedNode={
                  onDebugRunStartFromSelectedNode
                }
                onDebugRunStartToSelectedNode={onDebugRunStartToSelectedNode}
              />
            </div>
          }
        />
        <PopoverContent
          sideOffset={8}
          collisionPadding={5}
          className="bg-primary/50 backdrop-blur">
          <DebugStartPopover
            debugRunStarted={debugRunStarted}
            onDebugRunStart={onDebugRunStart}
          />
        </PopoverContent>
      </Popover>
    </div>
  );
};

const StopButton: React.FC<{
  jobStatus: string | undefined;
  showPopover: string | undefined;
  stopDisabled: boolean;
  onShowDebugStopPopover: () => void;
  onDebugRunStop: () => Promise<void>;
  onPopoverClose: () => void;
}> = ({
  jobStatus,
  showPopover,
  stopDisabled,
  onDebugRunStop,
  onShowDebugStopPopover,
  onPopoverClose,
}) => {
  const t = useT();

  return (
    <Popover
      open={showPopover === "debugStop"}
      onOpenChange={(open) => {
        if (!open) onPopoverClose();
      }}>
      <PopoverTrigger
        render={
          <IconButton
            className="shrink-0"
            disabled={
              stopDisabled ||
              !jobStatus ||
              (jobStatus !== "running" && jobStatus !== "queued")
            }
            tooltipText={t("Stop debug run of workflow")}
            tooltipOffset={tooltipOffset}
            icon={<StopIcon weight="thin" size={18} />}
            onClick={onShowDebugStopPopover}
          />
        }
      />
      <PopoverContent
        sideOffset={8}
        collisionPadding={5}
        className="bg-primary/50 backdrop-blur">
        {showPopover === "debugStop" && (
          <DebugStopPopover onDebugRunStop={onDebugRunStop} />
        )}
      </PopoverContent>
    </Popover>
  );
};

const DebugRunDropDownMenu: React.FC<{
  runDisabled: boolean;
  debugRunStarted: boolean;
  selectedNodeIds: string[];
  edges?: Edge[];
  showPopover: string | undefined;
  isSaving: boolean;
  jobStatus: string | undefined;
  debugJob: JobState | undefined;
  onDebugRunStartFromSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;
  onDebugRunStartToSelectedNode?: (
    node?: Node,
    nodes?: Node[],
  ) => Promise<void>;

  onShowDebugStartPopover: () => void;
}> = ({
  runDisabled,
  debugRunStarted,
  selectedNodeIds,
  edges,
  isSaving,
  jobStatus,
  debugJob,
  onDebugRunStartFromSelectedNode,
  onDebugRunStartToSelectedNode,
  onShowDebugStartPopover,
}) => {
  const t = useT();
  const { toast } = useToast();
  const { canDebugRunFromNode } = useEditorContext();
  const [showDropDownMenu, setShowDropDownMenu] = useState<boolean>(false);
  const { getNodes } = useReactFlow();
  const selectedNode =
    selectedNodeIds.length > 0
      ? (getNodes().find((node) => node.id === selectedNodeIds[0]) as
          Node | undefined)
      : undefined;

  return (
    <DropdownMenu open={showDropDownMenu} onOpenChange={setShowDropDownMenu}>
      <DropdownMenuTrigger
        render={
          <IconButton
            className={`w-3 self-center rounded-sm group-hover:bg-accent ${showDropDownMenu ? "bg-accent" : ""}
          ${
            debugRunStarted || jobStatus
              ? `h-[32px] ${
                  jobStatus === "running" || jobStatus === "queued"
                    ? "cursor-pointer dark:bg-primary/50"
                    : ""
                }`
              : "h-[36px] w-3"
          }
        `}
            tooltipText={t("Additional Debug Actions")}
            tooltipOffset={tooltipOffset}
            icon={<CaretDownIcon size={18} weight="light" />}
          />
        }
      />
      <DropdownMenuContent
        className="min-w-42.5 bg-primary/50 backdrop-blur select-none"
        align="start"
        sideOffset={8}
        alignOffset={-42}>
        <DropdownMenuItem
          className="flex items-center justify-between"
          disabled={runDisabled || debugRunStarted || isSaving}
          onClick={() => {
            setTimeout(() => {
              onShowDebugStartPopover();
            }, 180);
          }}>
          <div className="flex items-center gap-2">
            <PlayIcon weight="light" />
            <p>{t("Run Workflow")}</p>
          </div>
        </DropdownMenuItem>
        <DropdownMenuItem
          className="flex items-center justify-between"
          disabled={
            runDisabled ||
            isSaving ||
            !selectedNode ||
            selectedNode.type === "batch" ||
            selectedNode.type === "note" ||
            selectedNode.type === "writer" ||
            selectedNode.type === "subworkflow" ||
            getConnectedEdges([selectedNode], edges ?? []).length === 0 ||
            selectedNodeIds.length > 1 ||
            !debugJob?.jobId ||
            debugJob.status !== "completed" ||
            canDebugRunFromNode?.(selectedNode.id) === false
          }
          onClick={() => {
            setTimeout(() => {
              onDebugRunStartFromSelectedNode?.(selectedNode);
            }, 180);
          }}>
          <div className="flex items-center gap-2">
            <span className="relative flex items-center">
              <CircleIcon weight="fill" className="scale-60 transform" />
              <ArrowRightIcon
                weight="bold"
                className="absolute left-1.25 scale-80 transform"
              />
            </span>
            <p>{t("Run From Selected Action")}</p>
          </div>
        </DropdownMenuItem>
        <DropdownMenuItem
          className="flex items-center justify-between"
          disabled={
            runDisabled ||
            debugRunStarted ||
            isSaving ||
            !selectedNode ||
            selectedNodeIds.length > 1 ||
            selectedNode.type === "batch" ||
            selectedNode.type === "note" ||
            !!selectedNode.data.isDisabled ||
            jobStatus === "running" ||
            jobStatus === "queued"
          }
          onClick={() => {
            setTimeout(() => {
              onDebugRunStartToSelectedNode?.(selectedNode);
            }, 180);
          }}>
          <div className="flex items-center gap-2">
            <span className="relative flex items-center">
              <ArrowRightIcon weight="bold" className="scale-80 transform" />
              <CircleIcon
                weight="fill"
                className="absolute left-1.25 scale-60 transform"
              />
            </span>
            <p>{t("Run To Selected Action")}</p>
          </div>
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        {/* For bug reports and support: not shown anywhere else in the editor. */}
        <DropdownMenuItem
          className="flex items-center gap-2"
          disabled={!debugJob?.jobId}
          onClick={() => {
            if (!debugJob?.jobId) return;
            copyToClipboard(debugJob.jobId);
            toast({
              title: t("Copied to clipboard"),
              description: t("Debug run job ID copied to clipboard"),
            });
          }}>
          <CopyIcon weight="light" />
          <p>{t("Copy Job ID")}</p>
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
};
