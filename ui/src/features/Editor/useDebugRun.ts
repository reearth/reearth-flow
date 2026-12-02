import { useReactFlow } from "@xyflow/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Awareness } from "y-protocols/awareness";

import { useProject, useWorkflowVariables } from "@flow/lib/gql";
import { useJob } from "@flow/lib/gql/job";
import { useT } from "@flow/lib/i18n";
import { useDebugRunJob } from "@flow/lib/indexedDB";
import { useDebugAwareness } from "@flow/lib/yjs";
import { useCurrentProject } from "@flow/stores";
import type { AnyWorkflowVariable, Node, Workflow } from "@flow/types";
import {
  carryCustomizedValues,
  missingRequiredVariables,
  toVariableDefaults,
} from "@flow/utils";
import type { VariableDefaults } from "@flow/utils";
import { createEngineReadyWorkflow } from "@flow/utils/toEngineWorkflow/engineReadyWorkflow";
import { pickIncrementalStart } from "@flow/utils/toEngineWorkflow/pickIncrementalStart";
import {
  buildRunGraph,
  lastRunCovers,
  runnableNodeIds,
  trimWorkflowsToNode,
} from "@flow/utils/toEngineWorkflow/trimToNode";

import { toast } from "../NotificationSystem/useToast";

export default ({
  rawWorkflows,
  yAwareness,
}: {
  rawWorkflows: Workflow[];
  yAwareness: Awareness;
}) => {
  const t = useT();
  const [currentProject] = useCurrentProject();

  const { activeUsersDebugRuns, broadcastDebugRun } = useDebugAwareness({
    yAwareness,
    projectId: currentProject?.id,
  });

  const { useGetWorkflowVariables } = useWorkflowVariables();
  const { workflowVariables, refetch: refetchWorkflowVariables } =
    useGetWorkflowVariables(currentProject?.id ?? "");

  // The values the next run starts from, with the project defaults they were
  // built against, so a later default edit can tell which ones the user set.
  const [customDebugRun, setCustomDebugRun] = useState<
    { variables: AnyWorkflowVariable[]; defaults: VariableDefaults } | undefined
  >(undefined);
  const customDebugRunWorkflowVariables = customDebugRun?.variables;

  const { fitView } = useReactFlow();

  const { runProject } = useProject();
  const { useJobCancel } = useJob();

  const {
    debugJob,
    loaded: debugJobLoaded,
    updateDebugJob,
  } = useDebugRunJob(currentProject?.id);

  const restoredProjectIdRef = useRef<string | undefined>(undefined);
  const isStartingRef = useRef(false);

  useEffect(() => {
    if (!workflowVariables || !debugJobLoaded) return;

    const isFreshProject = restoredProjectIdRef.current !== currentProject?.id;
    restoredProjectIdRef.current = currentProject?.id;

    setCustomDebugRun((prev) => {
      const baseline =
        isFreshProject || !prev
          ? debugJob?.variables && {
              variables: debugJob.variables,
              defaults: debugJob.variableDefaults,
            }
          : prev;
      const defaults = toVariableDefaults(workflowVariables);

      if (!baseline) return { variables: workflowVariables, defaults };
      // Only values the user set carry over; the rest follow the defaults.
      return {
        variables: carryCustomizedValues(
          workflowVariables,
          baseline.variables,
          baseline.defaults,
        ),
        defaults,
      };
    });
  }, [
    workflowVariables,
    debugJobLoaded,
    debugJob?.variables,
    debugJob?.variableDefaults,
    currentProject?.id,
  ]);

  const runDebugWorkflow = useCallback(
    async ({
      previousJobId,
      startNodeId,
      endNodeId,
      overrideVariables,
    }: {
      previousJobId?: string;
      startNodeId?: string;
      endNodeId?: string;
      overrideVariables?: AnyWorkflowVariable[];
    } = {}) => {
      if (isStartingRef.current) return;
      isStartingRef.current = true;
      try {
        if (!currentProject) return;
        // The per-run copy is built once both the project's variables and the
        // saved debug state load; fall back to the project's variables so a
        // failed IndexedDB read doesn't block runs for good.
        const variablesForRun =
          overrideVariables ??
          customDebugRunWorkflowVariables ??
          workflowVariables;

        // Without the variables there is nothing to check required ones against,
        // and the run would go out with none set.
        if (!variablesForRun) {
          toast({
            title: t("Debug run not started"),
            description: t(
              "Workflow variables are still loading. Try again in a moment.",
            ),
            variant: "warning",
          });
          return;
        }

        // The variables dialog blocks this too, but every start path (including
        // re-running from a selected node) goes through here.
        const missing = missingRequiredVariables(variablesForRun);
        if (missing.length > 0) {
          toast({
            title: t("Debug run not started"),
            description: t(
              "These required workflow variables have no value: {{names}}",
              { names: missing.join(", ") },
            ),
            variant: "warning",
          });
          return;
        }
        let workflowsForRun = rawWorkflows;
        let reuse =
          previousJobId && startNodeId
            ? { previousJobId, startNodeId }
            : undefined;

        if (endNodeId) {
          const trimmed = trimWorkflowsToNode(rawWorkflows, endNodeId);
          if (!trimmed) return;
          workflowsForRun = trimmed.workflows;
          reuse = pickIncrementalStart({
            trimmedWorkflows: trimmed.workflows,
            selectedNodeId: endNodeId,
            lastRun: debugJob,
            variables: variablesForRun,
          });
        }

        const engineReadyWorkflow = createEngineReadyWorkflow(
          currentProject.name,
          variablesForRun,
          workflowsForRun,
        );

        if (!engineReadyWorkflow) return;

        const ranNodeIds = runnableNodeIds(workflowsForRun);

        const data = await runProject(
          currentProject.id,
          currentProject.workspaceId,
          engineReadyWorkflow,
          reuse?.previousJobId,
          reuse?.startNodeId,
          // Recorded on the job, so the run summary can show them to anyone
          // viewing the run.
          variablesForRun,
        );

        if (data.job) {
          // What the run's values are measured against. Without the project's
          // variables loaded the run used them as they were, so there is
          // nothing the user changed.
          const variableDefaults = toVariableDefaults(
            workflowVariables ?? variablesForRun,
          );
          if (overrideVariables) {
            setCustomDebugRun({
              variables: overrideVariables,
              defaults: variableDefaults,
            });
          }

          const { id: jobId, status } = data.job;
          await updateDebugJob(() =>
            jobId
              ? {
                  projectId: currentProject.id,
                  jobId,
                  status,
                  variables: variablesForRun,
                  variableDefaults,
                  startNodeId: reuse?.startNodeId,
                  endNodeId,
                  ranNodeIds,
                }
              : undefined,
          );
          fitView({ duration: 400, padding: 0.5 });
        }
      } finally {
        isStartingRef.current = false;
      }
    },
    [
      t,
      currentProject,
      customDebugRunWorkflowVariables,
      workflowVariables,
      rawWorkflows,
      debugJob,
      fitView,
      updateDebugJob,
      runProject,
    ],
  );

  const handleDebugRunStart = useCallback(
    async (overrideVariables?: AnyWorkflowVariable[]) => {
      await runDebugWorkflow({ overrideVariables });
    },
    [runDebugWorkflow],
  );

  const handleFromSelectedNodeDebugRunStart = useCallback(
    async (node?: Node, nodes?: Node[]) => {
      const selectedNode = node ?? nodes?.[0];
      if (!selectedNode || !debugJob?.jobId) return;
      await runDebugWorkflow({
        previousJobId: debugJob.jobId,
        startNodeId: selectedNode.id,
      });
    },
    [runDebugWorkflow, debugJob?.jobId],
  );

  const handleToSelectedNodeDebugRunStart = useCallback(
    async (node?: Node, nodes?: Node[]) => {
      const selectedNode = node ?? nodes?.[0];
      if (!selectedNode) return;
      await runDebugWorkflow({ endNodeId: selectedNode.id });
    },
    [runDebugWorkflow],
  );

  const runGraph = useMemo(() => buildRunGraph(rawWorkflows), [rawWorkflows]);

  const canDebugRunFromNode = useCallback(
    (nodeId: string) =>
      !debugJob?.ranNodeIds ||
      lastRunCovers(runGraph, debugJob.ranNodeIds, nodeId),
    [runGraph, debugJob?.ranNodeIds],
  );

  const handleResetDebugRunWorkflowVariables = useCallback(() => {
    if (!workflowVariables) return;
    setCustomDebugRun({
      variables: workflowVariables,
      defaults: toVariableDefaults(workflowVariables),
    });
  }, [workflowVariables]);

  const handleDebugRunStop = useCallback(async () => {
    const jobId = debugJob?.jobId;
    if (!jobId) return;

    const data = await useJobCancel(jobId);
    if (data.isSuccess) {
      await updateDebugJob((job) => (job?.jobId === jobId ? undefined : job));
      handleResetDebugRunWorkflowVariables();
    }
  }, [
    debugJob?.jobId,
    updateDebugJob,
    useJobCancel,
    handleResetDebugRunWorkflowVariables,
  ]);

  const loadExternalDebugJob = useCallback(
    async (jobId: string, userName: string) => {
      if (!currentProject || !debugJobLoaded) return;
      // Already viewing this run.
      if (debugJob?.jobId === jobId) return;

      const states = Array.from(yAwareness.getStates());
      const debugJobStatus = states.find(([, state]) =>
        state.debugRun ? state.debugRun.jobId === jobId : false,
      )?.[1]?.debugRun?.status;

      // Replaces this user's own run for the project.
      await updateDebugJob(() => ({
        projectId: currentProject.id,
        jobId,
        status: debugJobStatus,
        joinedUserName: userName,
      }));

      // Show toast after successful update
      toast({
        title: t("Now viewing {{userName}}'s debug run", {
          userName,
        }),
        description: t("You're now viewing {{userName}}'s debug session", {
          userName,
        }),
      });
    },
    [
      t,
      currentProject,
      debugJobLoaded,
      debugJob?.jobId,
      updateDebugJob,
      yAwareness,
    ],
  );

  useEffect(() => {
    broadcastDebugRun(
      debugJob?.jobId ?? null,
      debugJob?.status ? debugJob.status : undefined,
    );
  }, [debugJob?.jobId, debugJob?.status, broadcastDebugRun]);

  return {
    activeUsersDebugRuns,
    customDebugRunWorkflowVariables,
    workflowVariableDefaults: workflowVariables,
    refetchWorkflowVariables,
    handleDebugRunStart,
    handleFromSelectedNodeDebugRunStart,
    handleToSelectedNodeDebugRunStart,
    canDebugRunFromNode,
    handleDebugRunStop,
    handleResetDebugRunWorkflowVariables,
    loadExternalDebugJob,
  };
};
