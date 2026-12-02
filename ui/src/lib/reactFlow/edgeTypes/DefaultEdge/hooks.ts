import { useMemo } from "react";

import { useDebugRunJob } from "@flow/lib/indexedDB";
import { useCurrentProject } from "@flow/stores";

export default ({
  currentWorkflowId: _currentWorkflowId,
  sourceNodeId,
  sourcePortName,
}: {
  currentWorkflowId?: string;
  sourceNodeId: string;
  sourcePortName?: string | null;
}) => {
  const [currentProject] = useCurrentProject();
  const { debugJob: debugJobState } = useDebugRunJob(currentProject?.id);

  const jobStatus = useMemo(
    () => debugJobState?.status,
    [debugJobState?.status],
  );

  const hasIntermediateData = useMemo(
    () =>
      !!sourcePortName &&
      !!debugJobState?.availableIntermediateData?.some(
        (e) => e.nodeId === sourceNodeId && e.portName === sourcePortName,
      ),
    [debugJobState?.availableIntermediateData, sourceNodeId, sourcePortName],
  );

  return { jobStatus, hasIntermediateData };
};
