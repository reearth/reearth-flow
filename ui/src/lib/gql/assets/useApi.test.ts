import { renderHook } from "@testing-library/react";
import { ClientError } from "graphql-request";
import { beforeEach, describe, expect, test, vi } from "vitest";

import { useAsset } from "./useApi";

const createMutate = vi.fn();
const signMutate = vi.fn();
const putFileWithProgress = vi.fn();

vi.mock("./useQueries", () => ({
  useQueries: () => ({
    useGetAssetsQuery: vi.fn(),
    createAssetWithStandardUploadMutation: { mutateAsync: createMutate },
    createAssetDirectUploadMutation: { mutateAsync: signMutate },
    updateAssetMutation: { mutateAsync: vi.fn() },
    deleteAssetMutation: { mutateAsync: vi.fn() },
  }),
}));

vi.mock("./putFileWithProgress", () => ({
  putFileWithProgress: (...args: unknown[]) => putFileWithProgress(...args),
}));

vi.mock("@flow/features/NotificationSystem/useToast", () => ({
  useToast: () => ({ toast: vi.fn() }),
}));

vi.mock("@flow/lib/i18n", () => ({
  useT:
    () =>
    (key: string, values?: Record<string, unknown>): string =>
      key.replace(/{{(\w+)}}/g, (_, name) => String(values?.[name] ?? "")),
}));

const MB = 1024 * 1024;

const sizedFile = (size: number) => {
  const file = new File(["x"], "points.geojson");
  Object.defineProperty(file, "size", { value: size });
  return file;
};

const abortError = () => new DOMException("cancelled", "AbortError");

const planLimitError = () =>
  new ClientError(
    {
      errors: [
        {
          message:
            "this asset is larger than the workspace's plan allows: the limit is 5MB",
        },
      ] as never,
      status: 200,
      headers: new Headers(),
      body: "",
    },
    { query: "" },
  );

const create = (file: File, signal?: AbortSignal) => {
  const { result } = renderHook(() => useAsset());
  return result.current.createAsset("ws-1", file, { signal });
};

beforeEach(() => {
  createMutate.mockReset();
  signMutate.mockReset();
  putFileWithProgress.mockReset();
});

describe("useAsset().createAsset", () => {
  describe("standard upload", () => {
    test("returns the created asset", async () => {
      createMutate.mockResolvedValue({ id: "a1" });

      await expect(create(sizedFile(MB))).resolves.toEqual({
        status: "created",
        asset: { id: "a1" },
      });
      expect(signMutate).not.toHaveBeenCalled();
    });

    test("maps an abort to cancelled", async () => {
      createMutate.mockRejectedValue(abortError());

      await expect(create(sizedFile(MB))).resolves.toEqual({
        status: "cancelled",
      });
    });

    test("maps a plan limit to its message", async () => {
      createMutate.mockRejectedValue(planLimitError());

      await expect(create(sizedFile(MB))).resolves.toEqual({
        status: "failed",
        error:
          "This file is larger than this workspace's plan allows. The limit is 5MB.",
      });
    });

    test("reports a server error as failed even after the signal fired", async () => {
      const controller = new AbortController();
      createMutate.mockImplementation(async () => {
        controller.abort();
        throw new Error("boom");
      });

      await expect(create(sizedFile(MB), controller.signal)).resolves.toEqual({
        status: "failed",
        error: "There was an error when creating the asset.",
      });
    });
  });

  describe("direct upload", () => {
    const big = () => sizedFile(31 * MB);

    test("signs, PUTs, then registers the token", async () => {
      signMutate.mockResolvedValue({ url: "https://s/o", token: "tok" });
      putFileWithProgress.mockResolvedValue({
        status: 200,
        statusText: "OK",
        responseText: "",
      });
      createMutate.mockResolvedValue({ id: "a1" });

      await expect(create(big())).resolves.toEqual({
        status: "created",
        asset: { id: "a1" },
      });
      expect(createMutate).toHaveBeenCalledWith({
        workspaceId: "ws-1",
        token: "tok",
      });
    });

    test("maps an abort during the PUT to cancelled", async () => {
      signMutate.mockResolvedValue({ url: "https://s/o", token: "tok" });
      putFileWithProgress.mockRejectedValue(abortError());

      await expect(create(big())).resolves.toEqual({ status: "cancelled" });
      expect(createMutate).not.toHaveBeenCalled();
    });

    test("still registers when the signal fires after the PUT", async () => {
      const controller = new AbortController();
      signMutate.mockResolvedValue({ url: "https://s/o", token: "tok" });
      putFileWithProgress.mockImplementation(async () => {
        controller.abort();
        return { status: 200, statusText: "OK", responseText: "" };
      });
      createMutate.mockResolvedValue({ id: "a1" });

      await expect(create(big(), controller.signal)).resolves.toEqual({
        status: "created",
        asset: { id: "a1" },
      });
    });

    test("names the stage that failed", async () => {
      signMutate.mockResolvedValue({ url: "https://s/o", token: "tok" });
      putFileWithProgress.mockResolvedValue({
        status: 403,
        statusText: "Forbidden",
        responseText: "denied",
      });

      const result = await create(big());

      expect(result).toEqual({
        status: "failed",
        error:
          "Failed while Uploading the file to storage: PUT to storage returned 403 Forbidden. denied",
      });
    });
  });
});
