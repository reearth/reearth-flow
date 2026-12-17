import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { CreateAssetResult } from "@flow/types";

import { AssetUploadDialog } from "./AssetUploadDialog";

const createAsset =
  vi.fn<
    (
      workspaceId: string,
      file: File,
      options?: { signal?: AbortSignal },
    ) => Promise<CreateAssetResult>
  >();

vi.mock("@flow/lib/i18n", () => ({
  useT:
    () =>
    (key: string, values?: Record<string, unknown>): string =>
      key.replace(/{{(\w+)}}/g, (_, name) => String(values?.[name] ?? "")),
}));

vi.mock("@flow/features/NotificationSystem/useToast", () => ({
  useToast: () => ({ toast: vi.fn() }),
}));

vi.mock("@flow/lib/gql/assets", () => ({
  useAsset: () => ({ createAsset }),
}));

const file = (name: string) => new File(["abc"], name, { lastModified: 1 });

const renderDialog = (onOpenChange = vi.fn()) => {
  render(
    <AssetUploadDialog open workspaceId="ws-1" onOpenChange={onOpenChange} />,
  );
  return onOpenChange;
};

const drop = (files: File[]) => {
  const target = screen.getByText("Click or drag files to this area to upload");
  const dataTransfer = { files, types: ["Files"], dropEffect: "none" };
  fireEvent.dragEnter(target, { dataTransfer });
  fireEvent.dragOver(target, { dataTransfer });
  fireEvent.drop(target, { dataTransfer });
};

beforeEach(() => {
  createAsset.mockReset();
});

describe("AssetUploadDialog", () => {
  it("lists dropped files without uploading them", () => {
    renderDialog();

    drop([file("points.geojson"), file("table.csv")]);

    expect(screen.getByText("points.geojson")).toBeInTheDocument();
    expect(screen.getByText("table.csv")).toBeInTheDocument();
    expect(createAsset).not.toHaveBeenCalled();
  });

  it("shows each listed file's type icon", () => {
    renderDialog();

    drop([file("points.geojson"), file("TABLE.CSV")]);

    expect(screen.getByTestId("icon-fileGeoJSON")).toBeInTheDocument();
    expect(screen.getByTestId("icon-fileCSV")).toBeInTheDocument();
  });

  it("lists files picked from the file input", () => {
    renderDialog();

    fireEvent.change(screen.getByTestId("asset-upload-input"), {
      target: { files: [file("model.glb")] },
    });

    expect(screen.getByText("model.glb")).toBeInTheDocument();
  });

  it("names dropped files whose type is not supported", () => {
    renderDialog();

    drop([file("notes.exe")]);

    expect(screen.queryByText("notes.exe")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "These files were skipped because their type is not supported: notes.exe",
    );
  });

  it("removes a listed file", () => {
    renderDialog();
    drop([file("points.geojson")]);

    fireEvent.click(screen.getByRole("button", { name: "Remove" }));

    expect(screen.queryByText("points.geojson")).not.toBeInTheDocument();
  });

  it("disables Upload until a file is listed", () => {
    renderDialog();

    expect(screen.getByRole("button", { name: "Upload" })).toBeDisabled();
    drop([file("points.geojson")]);
    expect(screen.getByRole("button", { name: "Upload" })).toBeEnabled();
  });

  it("uploads on Upload and closes once every file is created", async () => {
    createAsset.mockResolvedValue({ status: "created" });
    const onOpenChange = renderDialog();
    drop([file("points.geojson"), file("table.csv")]);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Upload" }));
    });

    expect(createAsset).toHaveBeenCalledTimes(2);
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("stays open and shows the error when a file fails", async () => {
    createAsset.mockResolvedValue({ status: "failed", error: "too large" });
    const onOpenChange = renderDialog();
    drop([file("points.geojson")]);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Upload" }));
    });

    expect(screen.getByText("too large")).toBeInTheDocument();
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("Cancel during an upload aborts it, clears the list and closes", async () => {
    let signal: AbortSignal | undefined;
    createAsset.mockImplementation(
      (_ws, _f, options) =>
        new Promise((resolve) => {
          signal = options?.signal;
          signal?.addEventListener("abort", () =>
            resolve({ status: "cancelled" }),
          );
        }),
    );
    const onOpenChange = renderDialog();
    drop([file("points.geojson")]);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Upload" }));
    });
    expect(screen.getByText("Uploading 1 of 1")).toBeInTheDocument();

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    });

    expect(signal?.aborted).toBe(true);
    expect(screen.queryByText("points.geojson")).not.toBeInTheDocument();
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("does not close on Escape while uploading", async () => {
    createAsset.mockImplementation(() => new Promise(() => {}));
    const onOpenChange = renderDialog();
    drop([file("points.geojson")]);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Upload" }));
    });
    await act(async () => {
      fireEvent.keyDown(document.activeElement ?? document.body, {
        key: "Escape",
      });
    });

    expect(onOpenChange).not.toHaveBeenCalled();
    expect(screen.getByText("points.geojson")).toBeInTheDocument();
  });
});
