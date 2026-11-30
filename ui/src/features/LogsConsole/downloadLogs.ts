import type { UserFacingLog } from "@flow/types";
import { formatTimestamp } from "@flow/utils";

export type LogDownloadFormat = "csv" | "json";

export type LogCsvHeaders = {
  timestamp: string;
  nodeId: string;
  nodeName: string;
  level: string;
  message: string;
};

const BOM = "﻿";
const FORMULA_TRIGGER = /^[=+\-@\t\r]/;

const csvField = (value: string | undefined) => {
  const text = value ?? "";
  const safe = FORMULA_TRIGGER.test(text) ? `'${text}` : text;
  return `"${safe.replace(/"/g, '""')}"`;
};

export const logsToCsv = (
  logs: UserFacingLog[],
  headers: LogCsvHeaders,
): string =>
  BOM +
  [
    [
      headers.timestamp,
      headers.nodeId,
      headers.nodeName,
      headers.level,
      headers.message,
    ],
    ...logs.map(({ timestamp, nodeId, nodeName, level, message }) => [
      formatTimestamp(timestamp),
      nodeId,
      nodeName,
      level,
      message,
    ]),
  ]
    .map((row) => row.map(csvField).join(","))
    .join("\r\n") +
  "\r\n";

export const logsToJson = (jobId: string, logs: UserFacingLog[]): string =>
  JSON.stringify(
    {
      jobId,
      exportedAt: new Date().toISOString(),
      logs: logs.map(({ timestamp, level, nodeId, nodeName, message }) => ({
        timestamp,
        level,
        nodeId,
        nodeName,
        message,
      })),
    },
    null,
    2,
  ) + "\n";

type DownloadOptions =
  { format: "csv"; headers: LogCsvHeaders } | { format: "json" };

export const downloadLogs = (
  jobId: string,
  logs: UserFacingLog[],
  options: DownloadOptions,
) => {
  const blob =
    options.format === "csv"
      ? new Blob([logsToCsv(logs, options.headers)], {
          type: "text/csv;charset=utf-8",
        })
      : new Blob([logsToJson(jobId, logs)], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = `job_${jobId}_logs.${options.format}`;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
};
