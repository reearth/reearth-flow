import { useCallback } from "react";

import { useToast } from "@flow/features/NotificationSystem/useToast";
import { useT } from "@flow/lib/i18n";
import type {
  Asset,
  CreateAssetResult,
  DeleteAsset,
  UpdateAsset,
} from "@flow/types";
import type { PaginationOptions } from "@flow/types/paginationOptions";

import type {
  UpdateAssetInput,
  DeleteAssetInput,
  CreateAssetUploadInput,
} from "../__gen__/graphql";
import { usePlanLimitMessage } from "../policy/usePlanLimitMessage";

import { putFileWithProgress } from "./putFileWithProgress";
import type { UploadProgress, UploadResult } from "./putFileWithProgress";
import { useQueries } from "./useQueries";
// Files larger than 30MB will use direct upload
const MAX_STANDARD_UPLOAD_SIZE_MB = 30;

// A direct upload PUTs the whole file to storage in one request, which on a slow
// connection is legitimately long-running. Give up only once the transfer stops
// making progress, so a slow-but-moving upload is never cut off.
const UPLOAD_STALL_TIMEOUT_MS = 2 * 60 * 1000;

// GraphQL's Int is 32-bit. A larger file is sent without its size, and the
// server checks it against the plan once it is in storage instead.
const MAX_GRAPHQL_INT = 2 ** 31 - 1;

// Matched by name: a DOMException is not an Error instance in every runtime.
const isAbortError = (err: unknown) =>
  typeof err === "object" &&
  err !== null &&
  (err as { name?: unknown }).name === "AbortError";

export type CreateAssetOptions = {
  onProgress?: (progress: UploadProgress) => void;
  /** Aborting cancels the upload until the file has been fully sent. */
  signal?: AbortSignal;
};

export const useAsset = () => {
  const {
    useGetAssetsQuery,
    createAssetWithStandardUploadMutation,
    updateAssetMutation,
    deleteAssetMutation,
    createAssetDirectUploadMutation,
  } = useQueries();
  const { toast } = useToast();
  const t = useT();
  const planLimitMessage = usePlanLimitMessage();

  const useGetAssets = (
    workspaceId?: string,
    keyword?: string,
    paginationOptions?: PaginationOptions,
  ) => {
    const { data, ...rest } = useGetAssetsQuery(
      workspaceId,
      keyword,
      paginationOptions,
    );
    return {
      page: data,
      ...rest,
    };
  };

  const updateAsset = async (input: UpdateAssetInput): Promise<UpdateAsset> => {
    const { mutateAsync, ...rest } = updateAssetMutation;
    try {
      const asset: Asset | undefined = await mutateAsync(input);
      toast({
        title: t("Asset Updated"),
        description: t("Asset has been successfully updated."),
      });
      return { asset, ...rest };
    } catch (_err) {
      toast({
        title: t("Asset Could Not Be Updated"),
        description: t("There was an error when updating the asset."),
        variant: "destructive",
      });
      return { asset: undefined, ...rest };
    }
  };

  const deleteAsset = async (
    assetId: DeleteAssetInput,
  ): Promise<DeleteAsset> => {
    const { mutateAsync, ...rest } = deleteAssetMutation;
    try {
      const data = await mutateAsync(assetId);
      toast({
        title: t("Successful Deletion"),
        description: t(
          "Asset has been successfully deleted from your workspace.",
        ),
      });
      return { assetId: data.assetId, ...rest };
    } catch (_err) {
      toast({
        title: t("Asset Could Not Be Deleted"),
        description: t("There was an error when deleting the asset."),
        variant: "destructive",
      });
      return { assetId: undefined, ...rest };
    }
  };

  const createAssetUploadUrl = useCallback(
    async (input: CreateAssetUploadInput & { signal?: AbortSignal }) => {
      const { mutateAsync, ...rest } = createAssetDirectUploadMutation;

      try {
        const assetUpload = await mutateAsync({
          filename: input.filename,
          workspaceId: input.workspaceId,
          contentLength: input.contentLength,
          signal: input.signal,
        });

        return { assetUpload, requestError: undefined, ...rest };
      } catch (requestError) {
        return { assetUpload: undefined, requestError, ...rest };
      }
    },
    [createAssetDirectUploadMutation],
  );

  // Create asset with standard upload for files < 30MB
  const createAssetWithStandardUpload = useCallback(
    async ({
      workspaceId,
      file,
      onProgress,
      signal,
    }: CreateAssetOptions & {
      workspaceId: string;
      file: File;
    }): Promise<CreateAssetResult> => {
      try {
        const asset = await createAssetWithStandardUploadMutation.mutateAsync({
          workspaceId,
          file,
          onProgress,
          signal,
        });
        return { status: "created", asset };
      } catch (err) {
        if (isAbortError(err)) return { status: "cancelled" };
        return {
          status: "failed",
          error:
            planLimitMessage(err) ??
            t("There was an error when creating the asset."),
        };
      }
    },
    [createAssetWithStandardUploadMutation, t, planLimitMessage],
  );

  // Create asset with direct upload for files > 30MB
  const createAssetWithDirectUpload = useCallback(
    async ({
      workspaceId,
      file,
      onProgress,
      signal,
    }: CreateAssetOptions & {
      workspaceId: string;
      file: File;
    }): Promise<CreateAssetResult> => {
      let stage: "sign" | "upload" | "register" = "sign";
      try {
        // Sending the size lets the server refuse a file the plan does not
        // allow before any of it is uploaded.
        const { assetUpload, requestError } = await createAssetUploadUrl({
          workspaceId,
          filename: file.name,
          contentLength: file.size <= MAX_GRAPHQL_INT ? file.size : undefined,
          signal,
        });

        if (requestError) throw requestError;
        if (!assetUpload?.url || !assetUpload?.token) {
          throw new Error("Failed to get upload URL");
        }

        stage = "upload";
        const contentType = assetUpload.contentType || file.type;

        let uploadResponse: UploadResult;
        try {
          uploadResponse = await putFileWithProgress({
            url: assetUpload.url,
            file,
            headers: {
              "Content-Type": contentType,
              "Content-Encoding": assetUpload.contentEncoding,
            },
            stallTimeoutMs: UPLOAD_STALL_TIMEOUT_MS,
            onProgress,
            signal,
          });
        } catch (networkErr) {
          if (isAbortError(networkErr)) throw networkErr;
          throw new Error(
            `PUT to storage never completed: ${(networkErr as Error).message}. No HTTP response was received.`,
            { cause: networkErr },
          );
        }

        if (uploadResponse.status < 200 || uploadResponse.status >= 300) {
          throw new Error(
            `PUT to storage returned ${uploadResponse.status} ${uploadResponse.statusText}. ${uploadResponse.responseText.slice(0, 500)}`,
          );
        }

        // Registering is not cancellable: the file is already in storage, and
        // an unregistered upload would be left there with no asset to show it.
        stage = "register";
        const asset = await createAssetWithStandardUploadMutation.mutateAsync({
          workspaceId,
          token: assetUpload.token,
        });

        return { status: "created", asset };
      } catch (err) {
        if (isAbortError(err)) return { status: "cancelled" };
        const limitMessage = planLimitMessage(err);
        if (limitMessage) return { status: "failed", error: limitMessage };
        const stageLabel = {
          sign: t("Requesting the upload URL"),
          upload: t("Uploading the file to storage"),
          register: t("Registering the uploaded asset"),
        }[stage];
        return {
          status: "failed",
          error: t("Failed while {{stage}}: {{reason}}", {
            stage: stageLabel,
            reason: (err as Error).message,
          }),
        };
      }
    },
    [
      createAssetUploadUrl,
      createAssetWithStandardUploadMutation,
      t,
      planLimitMessage,
    ],
  );

  /**
   * Uploads one file as an asset, choosing the upload path by its size. It
   * never throws: the outcome, including a message for a failure, is returned.
   */
  const createAsset = useCallback(
    async (
      workspaceId: string,
      file: File,
      options: CreateAssetOptions = {},
    ): Promise<CreateAssetResult> => {
      const bytesInAMegabyte = 1024 * 1024;
      const maxStandardUploadSize =
        MAX_STANDARD_UPLOAD_SIZE_MB * bytesInAMegabyte;
      if (file.size > maxStandardUploadSize) {
        return await createAssetWithDirectUpload({
          workspaceId,
          file,
          ...options,
        });
      } else {
        return await createAssetWithStandardUpload({
          workspaceId,
          file,
          ...options,
        });
      }
    },
    [createAssetWithStandardUpload, createAssetWithDirectUpload],
  );

  return {
    useGetAssets,
    createAsset,
    createAssetUploadUrl,
    createAssetWithDirectUpload,
    updateAsset,
    deleteAsset,
  };
};
