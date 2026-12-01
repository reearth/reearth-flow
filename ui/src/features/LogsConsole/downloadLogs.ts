import type { UserFacingLog } from "@flow/types";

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

const pad = (value: number, length = 2) => String(value).padStart(length, "0");

const csvTimestamp = (input: string) => {
  const date = new Date(input);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}.${pad(date.getMilliseconds(), 3)}`;
};

const utcOffset = (date: Date) => {
  const minutes = -date.getTimezoneOffset();
  const sign = minutes < 0 ? "-" : "+";
  const abs = Math.abs(minutes);
  return `UTC${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`;
};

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
      `${headers.timestamp} (${utcOffset(new Date(logs[0]?.timestamp ?? Date.now()))})`,
      headers.nodeId,
      headers.nodeName,
      headers.level,
      headers.message,
    ],
    ...logs.map(({ timestamp, nodeId, nodeName, level, message }) => [
      csvTimestamp(timestamp),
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
