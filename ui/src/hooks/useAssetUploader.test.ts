import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";

import type { CreateAssetResult } from "@flow/types";

import useAssetUploader from "./useAssetUploader";

const toast = vi.fn();
const createAsset =
  vi.fn<
    (
      workspaceId: string,
      file: File,
      options?: { signal?: AbortSignal; onProgress?: (p: any) => void },
    ) => Promise<CreateAssetResult>
  >();

vi.mock("@flow/features/NotificationSystem/useToast", () => ({
  useToast: () => ({ toast }),
}));

vi.mock("@flow/lib/i18n", () => ({
  useT: () => (key: string) => key,
}));

vi.mock("@flow/lib/gql/assets", () => ({
  useAsset: () => ({ createAsset }),
}));

const file = (name: string, size = 10) =>
  new File(["x".repeat(size)], name, { lastModified: 1 });

const renderUploader = (onComplete = vi.fn()) =>
  renderHook(() => useAssetUploader({ workspaceId: "ws-1", onComplete }));

beforeEach(() => {
  toast.mockReset();
  createAsset.mockReset();
});

describe("useAssetUploader", () => {
  test("queues allowed files, skips unsupported ones and duplicates", () => {
    const { result } = renderUploader();

    act(() =>
      result.current.addFiles([
        file("a.geojson"),
        file("b.exe"),
        file("a.geojson"),
        file("C.CSV"),
      ]),
    );

    expect(result.current.queue.map((q) => q.file.name)).toEqual([
      "a.geojson",
      "C.CSV",
    ]);
    expect(result.current.rejectedNames).toEqual(["b.exe"]);
    expect(createAsset).not.toHaveBeenCalled();
  });

  test("removes a queued file", () => {
    const { result } = renderUploader();
    act(() => result.current.addFiles([file("a.geojson"), file("b.csv")]));

    act(() => result.current.removeFile(result.current.queue[0].id));

    expect(result.current.queue.map((q) => q.file.name)).toEqual(["b.csv"]);
  });

  test("uploads files one at a time and completes when all are created", async () => {
    const onComplete = vi.fn();
    const order: string[] = [];
    let inFlight = 0;
    createAsset.mockImplementation(async (_ws, f) => {
      inFlight++;
      expect(inFlight).toBe(1);
      order.push(f.name);
      await Promise.resolve();
      inFlight--;
      return { status: "created" };
    });
    const { result } = renderUploader(onComplete);
    act(() => result.current.addFiles([file("a.geojson"), file("b.csv")]));

    await act(() => result.current.upload());

    expect(order).toEqual(["a.geojson", "b.csv"]);
    expect(createAsset).toHaveBeenCalledWith(
      "ws-1",
      expect.any(File),
      expect.objectContaining({ signal: expect.any(AbortSignal) }),
    );
    expect(result.current.queue).toEqual([]);
    expect(result.current.isUploading).toBe(false);
    expect(onComplete).toHaveBeenCalledTimes(1);
    expect(toast).toHaveBeenCalledWith(
      expect.objectContaining({ title: "Assets Created" }),
    );
  });

  test("keeps failed files with their error and does not complete", async () => {
    const onComplete = vi.fn();
    createAsset
      .mockResolvedValueOnce({ status: "failed", error: "too large" })
      .mockResolvedValueOnce({ status: "created" });
    const { result } = renderUploader(onComplete);
    act(() => result.current.addFiles([file("a.geojson"), file("b.csv")]));

    await act(() => result.current.upload());

    expect(result.current.queue).toEqual([
      expect.objectContaining({ status: "failed", error: "too large" }),
    ]);
    expect(result.current.queue[0].file.name).toBe("a.geojson");
    expect(onComplete).not.toHaveBeenCalled();

    // Pressing Upload again retries only what is left.
    createAsset.mockResolvedValueOnce({ status: "created" });
    await act(() => result.current.upload());
    expect(createAsset).toHaveBeenCalledTimes(3);
    expect(createAsset.mock.calls[2][1].name).toBe("a.geojson");
    expect(result.current.queue).toEqual([]);
    expect(onComplete).toHaveBeenCalledTimes(1);
  });

  test("reset aborts the run, clears the list and frees the uploader", async () => {
    const onComplete = vi.fn();
    const signals: AbortSignal[] = [];
    createAsset.mockImplementation(
      (_ws, _f, options) =>
        new Promise((resolve) => {
          if (options?.signal) signals.push(options.signal);
          options?.signal?.addEventListener("abort", () =>
            resolve({ status: "cancelled" }),
          );
        }),
    );
    const { result } = renderUploader(onComplete);
    act(() => result.current.addFiles([file("a.geojson"), file("b.csv")]));

    let run: Promise<void> | undefined;
    act(() => {
      run = result.current.upload();
    });
    expect(result.current.isUploading).toBe(true);

    await act(async () => {
      result.current.reset();
      await run;
    });

    expect(signals[0].aborted).toBe(true);
    expect(createAsset).toHaveBeenCalledTimes(1);
    expect(result.current.queue).toEqual([]);
    expect(result.current.isUploading).toBe(false);
    expect(onComplete).not.toHaveBeenCalled();

    // A file added after closing can be uploaded straight away.
    createAsset.mockResolvedValueOnce({ status: "created" });
    act(() => result.current.addFiles([file("c.csv")]));
    await act(() => result.current.upload());
    expect(createAsset).toHaveBeenCalledTimes(2);
    expect(onComplete).toHaveBeenCalledTimes(1);
  });

  test("a run that outlives reset does not touch the next one", async () => {
    let finishFirst: (r: CreateAssetResult) => void = () => {};
    createAsset.mockImplementationOnce(
      // Stands in for registering a large upload, which ignores the signal.
      () => new Promise((resolve) => (finishFirst = resolve)),
    );
    const { result } = renderUploader();
    act(() => result.current.addFiles([file("a.geojson")]));

    let first: Promise<void> | undefined;
    act(() => {
      first = result.current.upload();
    });
    act(() => result.current.reset());
    act(() => result.current.addFiles([file("b.csv")]));

    await act(async () => {
      finishFirst({ status: "failed", error: "late" });
      await first;
    });

    expect(result.current.queue).toHaveLength(1);
    expect(result.current.queue[0]).toMatchObject({ status: "pending" });
    expect(result.current.queue[0].error).toBeUndefined();
    expect(result.current.queue[0].file.name).toBe("b.csv");
    expect(result.current.isUploading).toBe(false);
  });

  test("ignores new files while uploading", async () => {
    let finish: (r: CreateAssetResult) => void = () => {};
    createAsset.mockImplementation(
      () => new Promise((resolve) => (finish = resolve)),
    );
    const { result } = renderUploader();
    act(() => result.current.addFiles([file("a.geojson")]));

    let run: Promise<void> | undefined;
    act(() => {
      run = result.current.upload();
    });
    act(() => result.current.addFiles([file("b.csv")]));
    expect(result.current.queue).toHaveLength(1);

    await act(async () => {
      finish({ status: "created" });
      await run;
    });
  });
});
