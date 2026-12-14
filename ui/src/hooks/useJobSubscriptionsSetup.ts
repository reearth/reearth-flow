import { useCallback, useEffect, useMemo, useRef } from "react";

import type {
  OnJobStatusChangeSubscription,
  UserFacingLogFragment,
  UserFacingLogsSubscription,
} from "@flow/lib/gql/__gen__/graphql";
import { toJobStatus, toUserFacingLog } from "@flow/lib/gql/convert";
import { useSubscription } from "@flow/lib/gql/subscriptions/useSubscription";
import { useSubscriptionSetup } from "@flow/lib/gql/subscriptions/useSubscriptionSetup";
import { useDebugRuns } from "@flow/lib/indexedDB";
import type { JobStatus, UserFacingLog } from "@flow/types";

// Follows a kept debug run's status and saves it on the run, whether or not
// the canvas shows it.
export const useJobStatusSync = (
  accessToken?: string,
  jobId?: string,
  projectId?: string,
) => {
  const { ownRun, otherRuns, updateRun } = useDebugRuns(projectId);
  const run = [ownRun, ...otherRuns].find((r) => r?.jobId === jobId);

  const variables = useMemo(() => ({ jobId }), [jobId]);

  const jobStatusDataFormatter = useCallback(
    (data: OnJobStatusChangeSubscription) => {
      return toJobStatus(data.jobStatus);
    },
    [],
  );

  const finished = run?.status === "completed" || run?.status === "failed";

  useSubscriptionSetup<OnJobStatusChangeSubscription>(
    "GetSubscribedJobStatus",
    accessToken,
    variables,
    jobId,
    jobStatusDataFormatter,
    !jobId || finished,
  );

  const { data: realTimeJobStatus } = useSubscription(
    "GetSubscribedJobStatus",
    jobId,
    !jobId || finished,
  );

  useEffect(() => {
    if (!jobId || !run || run.status === realTimeJobStatus) return;
    updateRun(jobId, (prev) => ({
      ...prev,
      status: realTimeJobStatus as JobStatus | undefined,
    }));
  }, [realTimeJobStatus, run, jobId, updateRun]);
};

export default (accessToken?: string, jobId?: string, projectId?: string) => {
  const processedLogIds = useRef(new Set<string>());

  useJobStatusSync(accessToken, jobId, projectId);

  useEffect(() => {
    if (!jobId && processedLogIds.current.size > 0) {
      processedLogIds.current.clear();
    }
  }, [jobId]);

  const variables = useMemo(() => ({ jobId }), [jobId]);

  const userFacingLogsDataFormatter = useCallback(
    (
      data: UserFacingLogsSubscription,
      cachedData?: UserFacingLog[] | undefined,
    ) => {
      if (data?.userFacingLogs && (!cachedData || Array.isArray(cachedData))) {
        const cachedLogs = [...(cachedData ?? [])];
        // Get log data and transform it
        const rawLog = data.userFacingLogs as UserFacingLogFragment;
        const logEntry = toUserFacingLog(rawLog);

        // Create unique ID - IMPORTANT: Use 'status' not 'logLevel' after conversion
        const logId = `${logEntry.message}-${logEntry.level}-${logEntry.timestamp}`;

        // Skip if already processed
        if (processedLogIds.current.has(logId)) return;

        // Mark as processed
        processedLogIds.current.add(logId);

        // Add to local logs
        cachedLogs.push(logEntry);

        // Sort logs by timestamp
        cachedLogs.sort((a, b) => {
          const dateA = new Date(a.timestamp).getTime();
          const dateB = new Date(b.timestamp).getTime();
          return dateA - dateB;
        });

        // Update React Query cache
        return [...cachedLogs];
      }
    },
    [],
  );

  useSubscriptionSetup<UserFacingLogsSubscription, UserFacingLog[]>(
    "GetSubscribedUserFacingLogs",
    accessToken,
    variables,
    jobId,
    userFacingLogsDataFormatter,
    !jobId,
  );
};
