import { useEffect, useMemo, useRef, useState } from "react";

import useJobStarter from "@flow/features/WorkspaceJobs/useJobStarter";
import { useUser } from "@flow/lib/gql";
import { useJob } from "@flow/lib/gql/job";
import { useSubscription } from "@flow/lib/gql/subscriptions/useSubscription";
import { useDebugRunJob, useDebugRuns } from "@flow/lib/indexedDB";
import { useCurrentProject } from "@flow/stores";
import type { AnyWorkflowVariable, AwarenessUser } from "@flow/types";

import type { DebugRunRunner } from "./components/debugRunRows";

export default ({
  activeUsersDebugRuns,
  onDebugRunStart,
  onDebugRunStop,
  onResetDebugRunWorkflowVariables,
  refetchWorkflowVariables,
  onUserFocusedElement,
  customDebugRunWorkflowVariables,
}: {
  activeUsersDebugRuns?: AwarenessUser[];
  onDebugRunStart: () => Promise<void>;
  onDebugRunStop: () => Promise<void>;
  onResetDebugRunWorkflowVariables: () => void;
  onUserFocusedElement?: (isOpen: boolean) => void;
  refetchWorkflowVariables: () => void;
  customDebugRunWorkflowVariables: AnyWorkflowVariable[] | undefined;
}) => {
  const [currentProject] = useCurrentProject();
  const [showOverlayElement, setshowOverlayElement] = useState<
    | "debugStart"
    | "debugStop"
    | "debugRuns"
    | "debugWorkflowVariables"
    | undefined
  >(undefined);

  const handleShowDebugStartPopover = () => {
    onUserFocusedElement?.(true);
    setshowOverlayElement("debugStart");
  };
  const handleShowDebugStopPopover = () => {
    onUserFocusedElement?.(true);
    setshowOverlayElement("debugStop");
  };
  const handleShowDebugActiveRunsPopover = () => {
    onUserFocusedElement?.(true);
    setshowOverlayElement("debugRuns");
  };
  const handleShowDebugWorkflowVariablesDialog = () => {
    refetchWorkflowVariables();
    setshowOverlayElement("debugWorkflowVariables");
  };
  const handlePopoverClose = () => {
    onUserFocusedElement?.(false);
    setshowOverlayElement(undefined);
  };
  const [debugRunStarted, setDebugRunStarted] = useState(false);
  const isStartingRef = useRef(false);

  const { useGetJob } = useJob();

  const { debugJob: debugJobState, updateDebugJob } = useDebugRunJob(
    currentProject?.id,
  );

  const { job, refetch } = useGetJob(debugJobState?.jobId);

  const debugJob = job;

  const { ownRun } = useDebugRuns(currentProject?.id);
  const { useGetMe } = useUser();
  const { me } = useGetMe();
  const { runBy } = useJobStarter();

  // Who started the run the canvas shows, when it is not the user's own.
  const shownRunRunner = useMemo((): DebugRunRunner | undefined => {
    const jobId = debugJobState?.jobId;
    if (!jobId || jobId === ownRun?.jobId) return undefined;
    const live = activeUsersDebugRuns?.find(
      (user) => user.debugRun?.jobId === jobId,
    );
    if (live) {
      return {
        name: live.userName,
        photoURL: live.photoURL,
        color: live.color,
      };
    }
    if (debugJob?.id === jobId && debugJob.runById) {
      if (debugJob.runById === me?.id) {
        return { name: me.name, photoURL: me.photoURL };
      }
      return runBy(debugJob);
    }
    return debugJobState.joinedUserName
      ? { name: debugJobState.joinedUserName }
      : undefined;
  }, [
    debugJobState?.jobId,
    debugJobState?.joinedUserName,
    ownRun?.jobId,
    activeUsersDebugRuns,
    debugJob,
    me,
    runBy,
  ]);

  const { data: realTimeJobStatus } = useSubscription(
    "GetSubscribedJobStatus",
    debugJobState?.jobId,
    !debugJob ||
      debugJob?.status === "completed" ||
      debugJob?.status === "failed" ||
      debugJob?.status === "cancelled",
  );

  const jobStatus = useMemo(
    () => realTimeJobStatus ?? debugJob?.status ?? undefined,
    [realTimeJobStatus, debugJob],
  );

  useEffect(() => {
    if (
      debugRunStarted &&
      (jobStatus === "completed" ||
        jobStatus === "failed" ||
        jobStatus === "cancelled")
    ) {
      setDebugRunStarted(false);
    } else if (!debugRunStarted && jobStatus === "running") {
      setDebugRunStarted(true);
    }
  }, [debugJob, jobStatus, debugRunStarted]);

  const handleDebugRunStart = async () => {
    if (isStartingRef.current) return;
    isStartingRef.current = true;
    try {
      if (
        customDebugRunWorkflowVariables &&
        customDebugRunWorkflowVariables.length > 0
      ) {
        handleShowDebugWorkflowVariablesDialog();
      } else {
        setDebugRunStarted(true);
        handlePopoverClose();
        try {
          await onDebugRunStart();
        } catch (e) {
          setDebugRunStarted(false);
          throw e;
        }
      }
    } finally {
      isStartingRef.current = false;
    }
  };

  const handleDebugRunStop = async () => {
    await onDebugRunStop();
    setDebugRunStarted(false);
    handlePopoverClose();
  };

  const isShowingOwnRun =
    !debugJobState || debugJobState.jobId === ownRun?.jobId;

  // Clearing someone else's run only closes it; the user's own variables stay.
  const handleDebugRunReset = async () => {
    await updateDebugJob(() => undefined);
    if (isShowingOwnRun) onResetDebugRunWorkflowVariables();
  };

  useEffect(() => {
    if (
      (realTimeJobStatus === "completed" ||
        realTimeJobStatus === "failed" ||
        realTimeJobStatus === "cancelled") &&
      debugJobState?.status !== realTimeJobStatus
    ) {
      refetch();
    }
  }, [realTimeJobStatus, debugJobState, refetch]);

  return {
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
  };
};
