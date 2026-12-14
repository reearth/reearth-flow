import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { UserFacingLog } from "@flow/types";
import { UserFacingLogLevel } from "@flow/types";

import { logsToCsv, logsToJson } from "./downloadLogs";

import LogsConsole from ".";

const useGetJob = vi.hoisted(() => vi.fn());
const useSubscription = vi.hoisted(() => vi.fn());

vi.mock("@flow/lib/gql/job", () => ({
  useJob: () => ({ useGetJob }),
}));

vi.mock("@flow/lib/gql/subscriptions/useSubscription", () => ({
  useSubscription,
}));

type Job = { id: string; status: string; userFacingLogsURL?: string };

const finishedJob = (id: string): Job => ({
  id,
  status: "completed",
  userFacingLogsURL: `https://example.com/${id}/logs.jsonl`,
});

const logLine = (message: string) =>
  JSON.stringify({
    nodeId: "node-1",
    nodeName: "Reader",
    level: "INFO",
    message,
    timestamp: "2026-10-07T10:00:00Z",
  });

const liveLog = (jobId: string, message: string): UserFacingLog => ({
  jobId,
  nodeId: "node-1",
  nodeName: "Reader",
  level: UserFacingLogLevel.Info,
  message,
  timestamp: "2026-10-07T10:00:00Z",
});

/** A log file response the test resolves by hand, to order the races. */
const deferredResponse = () => {
  let resolve!: (body: string) => void;
  const body = new Promise<string>((r) => (resolve = r));
  return { response: { ok: true, text: () => body }, resolve };
};

describe("LogsConsole", () => {
  let jobs: Record<string, Job>;
  let liveLogs: Record<string, UserFacingLog[]>;
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    jobs = {};
    liveLogs = {};
    useGetJob.mockImplementation((jobId: string) => ({ job: jobs[jobId] }));
    useSubscription.mockImplementation((_key: string, jobId: string) => ({
      data: liveLogs[jobId],
    }));
    fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  // The debug panel keeps this console mounted when a new run replaces a
  // finished one, so logs fetched for the finished run must not carry over.
  test("drops a finished run's logs when a new run starts", async () => {
    jobs["job-a"] = finishedJob("job-a");
    jobs["job-b"] = { id: "job-b", status: "running" };
    fetchMock.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(logLine("from the previous run")),
    });

    const { rerender } = render(<LogsConsole jobId="job-a" />);
    expect(
      await screen.findByText("from the previous run"),
    ).toBeInTheDocument();

    rerender(<LogsConsole jobId="job-b" />);

    expect(screen.queryByText("from the previous run")).not.toBeInTheDocument();
  });

  test("shows the new run's live logs while the old run's file is still loading", async () => {
    jobs["job-a"] = finishedJob("job-a");
    jobs["job-b"] = { id: "job-b", status: "running" };
    liveLogs["job-b"] = [liveLog("job-b", "live from the new run")];
    const a = deferredResponse();
    fetchMock.mockResolvedValue(a.response);

    const { rerender } = render(<LogsConsole jobId="job-a" />);
    rerender(<LogsConsole jobId="job-b" />);

    // Not held behind the loading skeleton by job A's request.
    expect(screen.getByText("live from the new run")).toBeInTheDocument();

    await act(async () => a.resolve(logLine("late from the old run")));

    expect(screen.getByText("live from the new run")).toBeInTheDocument();
    expect(screen.queryByText("late from the old run")).not.toBeInTheDocument();
  });

  test("a late response for the old run does not replace the new run's logs", async () => {
    jobs["job-a"] = finishedJob("job-a");
    jobs["job-b"] = finishedJob("job-b");
    const a = deferredResponse();
    const b = deferredResponse();
    fetchMock.mockImplementation((url: string) =>
      Promise.resolve(url.includes("job-a") ? a.response : b.response),
    );

    const { rerender } = render(<LogsConsole jobId="job-a" />);
    rerender(<LogsConsole jobId="job-b" />);

    await act(async () => b.resolve(logLine("from the new run")));
    expect(screen.getByText("from the new run")).toBeInTheDocument();

    await act(async () => a.resolve(logLine("late from the old run")));

    expect(screen.getByText("from the new run")).toBeInTheDocument();
    expect(screen.queryByText("late from the old run")).not.toBeInTheDocument();
    // Nor does it knock job B's result out and send it back for a refetch.
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  test("aborts the old run's request when the job changes", () => {
    jobs["job-a"] = finishedJob("job-a");
    jobs["job-b"] = { id: "job-b", status: "running" };
    fetchMock.mockReturnValue(new Promise(() => {}));

    const { rerender } = render(<LogsConsole jobId="job-a" />);
    const { signal } = fetchMock.mock.calls[0][1] as RequestInit;
    expect(signal?.aborted).toBe(false);

    rerender(<LogsConsole jobId="job-b" />);

    expect(signal?.aborted).toBe(true);
  });
  test.each(["failed", "cancelled"])(
    "reads the stored log file for a %s run",
    async (status) => {
      jobs["job-a"] = { ...finishedJob("job-a"), status };
      fetchMock.mockResolvedValue({
        ok: true,
        text: () => Promise.resolve(logLine("from the stored file")),
      });

      render(<LogsConsole jobId="job-a" />);

      expect(
        await screen.findByText("from the stored file"),
      ).toBeInTheDocument();
    },
  );

  test("a finished run with no log lines shows the empty state", async () => {
    jobs["job-a"] = finishedJob("job-a");
    fetchMock.mockResolvedValue({ ok: true, text: () => Promise.resolve("") });

    render(<LogsConsole jobId="job-a" />);

    expect(await screen.findByText("No Logs Available")).toBeInTheDocument();
  });

  test("a missing log file shows the empty state instead of loading", async () => {
    jobs["job-a"] = { ...finishedJob("job-a"), status: "cancelled" };
    fetchMock.mockResolvedValue({
      ok: false,
      text: () => Promise.resolve("<Error>NoSuchKey</Error>"),
    });

    render(<LogsConsole jobId="job-a" />);

    expect(await screen.findByText("No Logs Available")).toBeInTheDocument();
    expect(screen.queryByText(/NoSuchKey/)).not.toBeInTheDocument();
  });

  test("a missing log file keeps the live logs the run still has", async () => {
    jobs["job-a"] = { ...finishedJob("job-a"), status: "cancelled" };
    liveLogs["job-a"] = [liveLog("job-a", "still live")];
    fetchMock.mockResolvedValue({ ok: false, text: () => Promise.resolve("") });

    render(<LogsConsole jobId="job-a" />);

    await act(async () => {});
    expect(screen.getByText("still live")).toBeInTheDocument();
  });

  test("download is off while the run is still streaming logs", () => {
    jobs["job-a"] = { id: "job-a", status: "running" };
    liveLogs["job-a"] = [liveLog("job-a", "live line")];

    render(<LogsConsole jobId="job-a" />);

    expect(
      screen.getByRole("button", { name: "Download Logs" }),
    ).toBeDisabled();
  });

  test("download is off when a finished run has no stored log file", async () => {
    jobs["job-a"] = finishedJob("job-a");
    liveLogs["job-a"] = [liveLog("job-a", "still live")];
    fetchMock.mockResolvedValue({ ok: false, text: () => Promise.resolve("") });

    render(<LogsConsole jobId="job-a" />);

    await act(async () => {});
    expect(
      screen.getByRole("button", { name: "Download Logs" }),
    ).toBeDisabled();
  });

  const captureDownload = () => {
    const download: { blob?: Blob; name?: string } = {};
    const createObjectURL = vi.fn((b: Blob) => {
      download.blob = b;
      return "blob:logs";
    });
    const revokeObjectURL = vi.fn();
    vi.stubGlobal("URL", { ...URL, createObjectURL, revokeObjectURL });
    const click = vi
      .spyOn(HTMLAnchorElement.prototype, "click")
      .mockImplementation(function (this: HTMLAnchorElement) {
        download.name = this.download;
        expect(this.href).toBe("blob:logs");
      });
    return { download, click, revokeObjectURL };
  };

  const renderFinishedWithStoredFile = async () => {
    jobs["job-a"] = finishedJob("job-a");
    liveLogs["job-a"] = [liveLog("job-a", "live line")];
    fetchMock.mockResolvedValue({
      ok: true,
      text: () => Promise.resolve(logLine("from the stored file")),
    });
    render(<LogsConsole jobId="job-a" />);
    await screen.findByText("from the stored file");
  };

  test("downloads the stored log file of a finished run as CSV, named for the job", async () => {
    const { download, click, revokeObjectURL } = captureDownload();
    await renderFinishedWithStoredFile();

    fireEvent.click(screen.getByRole("button", { name: "Download Logs" }));

    expect(click).toHaveBeenCalledOnce();
    expect(download.name).toBe("job_job-a_logs.csv");
    expect(revokeObjectURL).toHaveBeenCalledWith("blob:logs");
    const text = await download.blob?.text();
    expect(text).toContain("from the stored file");
    expect(text).not.toContain("live line");
    click.mockRestore();
  });

  test("offers a JSON download from the format menu", async () => {
    const { download, click } = captureDownload();
    await renderFinishedWithStoredFile();

    fireEvent.click(screen.getByRole("button", { name: "Download Format" }));
    fireEvent.click(await screen.findByText("Download as JSON"));

    expect(click).toHaveBeenCalledOnce();
    expect(download.name).toBe("job_job-a_logs.json");
    const parsed = JSON.parse((await download.blob?.text()) ?? "");
    expect(parsed.jobId).toBe("job-a");
    expect(parsed.logs).toHaveLength(1);
    expect(parsed.logs[0].message).toBe("from the stored file");
    click.mockRestore();
  });
});

const headers = {
  timestamp: "Timestamp",
  nodeId: "Action Id",
  nodeName: "Action Name",
  level: "Status",
  message: "Message",
};

describe("logsToCsv", () => {
  test("starts with a BOM so Excel reads UTF-8, then a header row and one row per log", () => {
    vi.stubEnv("TZ", "Asia/Tokyo");
    const csv = logsToCsv(
      [
        liveLog("job-a", "first"),
        {
          ...liveLog("job-a", "読み込み完了"),
          timestamp: "2026-10-07T10:00:00.123456789Z",
        },
      ],
      headers,
    );
    vi.unstubAllEnvs();

    expect(csv.startsWith("\uFEFF")).toBe(true);
    expect(csv.slice(1).split("\r\n")).toEqual([
      '"Timestamp (UTC+09:00)","Action Id","Action Name","Status","Message"',
      '"2026-10-07 19:00:00.000","node-1","Reader","INFO","first"',
      '"2026-10-07 19:00:00.123","node-1","Reader","INFO","読み込み完了"',
      "",
    ]);
  });

  test("keeps commas, quotes and line breaks inside one field", () => {
    const csv = logsToCsv(
      [liveLog("job-a", 'bad value "x", at\nline 2')],
      headers,
    );

    expect(csv).toContain('"bad value ""x"", at\nline 2"');
  });

  test.each(["=SUM(A1)", "+1", "-1", "@cmd"])(
    "stops Excel running %s as a formula",
    (message) => {
      const csv = logsToCsv([liveLog("job-a", message)], headers);

      expect(csv).toContain(`"'${message}"`);
    },
  );

  test("writes empty cells for a log without a node", () => {
    const csv = logsToCsv(
      [
        {
          ...liveLog("job-a", "job level"),
          nodeId: undefined,
          nodeName: undefined,
        },
      ],
      headers,
    );

    expect(csv).toContain(',"","","INFO","job level"');
  });
});

describe("logsToJson", () => {
  test("wraps the stored file's fields with the job id", () => {
    const parsed = JSON.parse(
      logsToJson("job-a", [
        liveLog("job-a", "first"),
        liveLog("job-a", "second"),
      ]),
    );

    expect(parsed.jobId).toBe("job-a");
    expect(typeof parsed.exportedAt).toBe("string");
    expect(parsed.logs).toEqual([
      {
        timestamp: "2026-10-07T10:00:00Z",
        level: "INFO",
        nodeId: "node-1",
        nodeName: "Reader",
        message: "first",
      },
      {
        timestamp: "2026-10-07T10:00:00Z",
        level: "INFO",
        nodeId: "node-1",
        nodeName: "Reader",
        message: "second",
      },
    ]);
  });
});
