import { CaretDownIcon, DownloadIcon } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";

import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
  IconButton,
} from "@flow/components";
import { LogsTable } from "@flow/components/LogsTable";
import { useJob } from "@flow/lib/gql/job";
import { useSubscription } from "@flow/lib/gql/subscriptions/useSubscription";
import { useT } from "@flow/lib/i18n";
import type { AppColumnDef } from "@flow/lib/table/features";
import type { UserFacingLog } from "@flow/types";
import { formatTimestamp } from "@flow/utils";
import { parseJSONL } from "@flow/utils/jsonl";

import { downloadLogs } from "./downloadLogs";
import type { LogCsvHeaders } from "./downloadLogs";

type LogsConsoleProps = {
  jobId: string;
  leadingActions?: ReactNode;
};

const LogsConsole: React.FC<LogsConsoleProps> = ({ jobId, leadingActions }) => {
  const t = useT();
  const headers: LogCsvHeaders = {
    timestamp: t("Timestamp"),
    nodeId: t("Action Id"),
    nodeName: t("Action Name"),
    level: t("Status"),
    message: t("Message"),
  };
  const columns: AppColumnDef<UserFacingLog>[] = [
    {
      accessorKey: "timestamp",
      header: headers.timestamp,
      cell: ({ getValue }) => formatTimestamp(getValue<string>()),
    },
    {
      accessorKey: "nodeId",
      header: headers.nodeId,
    },
    {
      accessorKey: "nodeName",
      header: headers.nodeName,
    },
    {
      accessorKey: "level",
      header: headers.level,
    },
    {
      accessorKey: "message",
      header: headers.message,
    },
  ];

  const { useGetJob } = useJob();

  const debugJob = useGetJob(jobId).job;

  const { data: liveLogs } = useSubscription(
    "GetSubscribedUserFacingLogs",
    jobId,
  );

  const [fetchedLogs, setFetchedLogs] = useState<{
    jobId: string;
    logs: UserFacingLog[];
  } | null>(null);
  const [failedJobId, setFailedJobId] = useState<string | null>(null);

  const isFinished =
    debugJob?.status === "completed" ||
    debugJob?.status === "failed" ||
    debugJob?.status === "cancelled";
  const logsUrl =
    debugJob?.id === jobId && isFinished
      ? debugJob.userFacingLogsURL
      : undefined;

  const urlLogs = fetchedLogs?.jobId === jobId ? fetchedLogs.logs : null;
  const hasFetched = urlLogs !== null;
  const canDownload = !!urlLogs?.length;

  const isFetchingLogsUrl = !!logsUrl && !hasFetched && failedJobId !== jobId;

  const logs = useMemo(
    () => (urlLogs?.length ? urlLogs : liveLogs || []),
    [liveLogs, urlLogs],
  );

  useEffect(() => {
    if (!logsUrl || hasFetched) return;

    // Aborted on cleanup, so a response for a job this console has moved on
    // from is dropped instead of landing on the next one.
    const controller = new AbortController();
    (async () => {
      try {
        const response = await fetch(logsUrl, { signal: controller.signal });
        if (!response.ok) {
          if (controller.signal.aborted) return;
          setFetchedLogs({ jobId, logs: [] });
          return;
        }
        const textData = await response.text();
        if (controller.signal.aborted) return;
        // Logs are JSONL there we have ensure they are parsed correctly and cleaned to be used
        const logsArray = parseJSONL(textData, {
          transform: (parsedLog) => {
            return {
              nodeId: parsedLog.nodeId,
              jobId,
              message: parsedLog.message,
              timestamp: parsedLog.timestamp,
              level: parsedLog.level,
              nodeName: parsedLog.nodeName,
            };
          },
          onError: (error, line, index) => {
            console.warn(
              `Skipping malformed log at line ${index}:`,
              line.substring(0, 100),
            );
            console.error("Error:", error);
          },
        });
        setFetchedLogs({ jobId, logs: logsArray });
      } catch (error) {
        if (controller.signal.aborted) return;
        console.error("Error fetching logs:", error);
        setFailedJobId(jobId);
      }
    })();

    return () => controller.abort();
  }, [jobId, logsUrl, hasFetched]);

  return (
    <LogsTable
      columns={columns}
      data={logs}
      isFetching={isFetchingLogsUrl || (!logs.length && !isFinished)}
      leadingActions={
        <>
          {leadingActions}
          <div className="flex">
            <IconButton
              className="rounded-r-none"
              size="icon"
              variant="outline"
              tooltipText={t("Download Logs")}
              aria-label={t("Download Logs")}
              disabled={!canDownload}
              onClick={() =>
                urlLogs &&
                downloadLogs(jobId, urlLogs, { format: "csv", headers })
              }
              icon={<DownloadIcon />}
            />
            <DropdownMenu>
              <DropdownMenuTrigger
                disabled={!canDownload}
                render={
                  <IconButton
                    className="w-5 rounded-l-none border-l-0"
                    size="icon"
                    variant="outline"
                    aria-label={t("Download Format")}
                    disabled={!canDownload}
                    icon={<CaretDownIcon size={10} />}
                  />
                }
              />
              <DropdownMenuContent align="end">
                <DropdownMenuItem
                  onClick={() =>
                    urlLogs &&
                    downloadLogs(jobId, urlLogs, { format: "csv", headers })
                  }>
                  {t("Download as CSV")}
                </DropdownMenuItem>
                <DropdownMenuItem
                  onClick={() =>
                    urlLogs && downloadLogs(jobId, urlLogs, { format: "json" })
                  }>
                  {t("Download as JSON")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </>
      }
      selectColumns
      showFiltering
    />
  );
};

export default LogsConsole;
