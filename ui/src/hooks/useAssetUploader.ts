import { useCallback, useEffect, useRef, useState } from "react";

import { useToast } from "@flow/features/NotificationSystem/useToast";
import { ALLOWED_ASSET_IMPORT_EXTENSIONS } from "@flow/global-constants";
import { useAsset } from "@flow/lib/gql/assets";
import { useT } from "@flow/lib/i18n";

export type QueuedAssetStatus = "pending" | "uploading" | "failed";

export type QueuedAsset = {
  id: string;
  file: File;
  status: QueuedAssetStatus;
  /** 0-100 while uploading. */
  percent?: number;
  error?: string;
};

const ALLOWED_EXTENSIONS = ALLOWED_ASSET_IMPORT_EXTENSIONS.split(",").map(
  (ext) => ext.trim().toLowerCase(),
);

// `accept` on the file input does not filter dropped files, so both paths are
// checked here. A dropped folder has no extension and is reported as skipped.
export const isAllowedAssetFile = (file: File) => {
  const name = file.name.toLowerCase();
  return ALLOWED_EXTENSIONS.some((ext) => name.endsWith(ext));
};

const fileKey = (file: File) =>
  `${file.name}:${file.size}:${file.lastModified}`;

/**
 * The files picked in the asset uploader. Nothing is sent until `upload` runs,
 * which uploads them one at a time; created files leave the queue and failed
 * ones stay, with their error, so that `upload` retries them.
 */
export default ({
  workspaceId,
  onComplete,
}: {
  workspaceId: string;
  /** Called once every file in the queue has been uploaded. */
  onComplete?: () => void;
}) => {
  const t = useT();
  const { toast } = useToast();
  const { createAsset } = useAsset();

  const [queue, setQueue] = useState<QueuedAsset[]>([]);
  const [rejectedNames, setRejectedNames] = useState<string[]>([]);
  const [isUploading, setIsUploading] = useState(false);
  const [currentIndex, setCurrentIndex] = useState(0);
  const [totalToUpload, setTotalToUpload] = useState(0);
  const abortRef = useRef<AbortController | undefined>(undefined);

  // An upload left running by an unmounted dialog would report to nothing.
  useEffect(() => () => abortRef.current?.abort(), []);

  const updateItem = useCallback(
    (id: string, patch: Partial<QueuedAsset>) =>
      setQueue((items) =>
        items.map((item) => (item.id === id ? { ...item, ...patch } : item)),
      ),
    [],
  );

  const addFiles = useCallback(
    (files: FileList | File[]) => {
      if (isUploading) return;
      const incoming = Array.from(files);
      const allowed = incoming.filter(isAllowedAssetFile);
      setRejectedNames(
        incoming.filter((f) => !isAllowedAssetFile(f)).map((f) => f.name),
      );
      setQueue((items) => {
        const seen = new Set(items.map((item) => fileKey(item.file)));
        const added: QueuedAsset[] = [];
        for (const file of allowed) {
          const key = fileKey(file);
          // A file already listed is not listed again, and nothing is reported.
          if (seen.has(key)) continue;
          seen.add(key);
          added.push({ id: crypto.randomUUID(), file, status: "pending" });
        }
        return [...items, ...added];
      });
    },
    [isUploading],
  );

  const removeFile = useCallback(
    (id: string) => {
      if (isUploading) return;
      setQueue((items) => items.filter((item) => item.id !== id));
    },
    [isUploading],
  );

  // Closing the dialog also lands here. A step that cannot be cancelled may
  // still finish afterwards, but its run no longer touches this state.
  const reset = useCallback(() => {
    abortRef.current?.abort();
    abortRef.current = undefined;
    setQueue([]);
    setRejectedNames([]);
    setIsUploading(false);
    setCurrentIndex(0);
    setTotalToUpload(0);
  }, []);

  const upload = useCallback(async () => {
    // The ref, unlike state, is already set if Upload is pressed twice before
    // a re-render.
    if (abortRef.current || !queue.length || !workspaceId) return;

    const controller = new AbortController();
    abortRef.current = controller;
    const isCurrent = () => abortRef.current === controller;
    setIsUploading(true);
    setTotalToUpload(queue.length);
    setRejectedNames([]);

    let created = 0;
    let failed = 0;
    for (const [index, item] of queue.entries()) {
      if (!isCurrent()) break;
      setCurrentIndex(index + 1);
      updateItem(item.id, {
        status: "uploading",
        percent: 0,
        error: undefined,
      });

      const result = await createAsset(workspaceId, item.file, {
        signal: controller.signal,
        onProgress: ({ percent }) => {
          if (isCurrent()) updateItem(item.id, { percent });
        },
      });

      if (result.status === "created") created++;
      if (!isCurrent()) continue;
      if (result.status === "created") {
        setQueue((items) => items.filter((i) => i.id !== item.id));
      } else if (result.status === "failed") {
        failed++;
        updateItem(item.id, {
          status: "failed",
          percent: undefined,
          error: result.error,
        });
      } else {
        updateItem(item.id, { status: "pending", percent: undefined });
      }
    }

    if (created) {
      toast({
        title: created === 1 ? t("Asset Created") : t("Assets Created"),
        description:
          created === 1
            ? t("Asset has been successfully created.")
            : t("{{number}} assets have been successfully created.", {
                number: created,
              }),
      });
    }

    if (!isCurrent()) return;
    abortRef.current = undefined;
    setIsUploading(false);
    if (!failed) onComplete?.();
  }, [queue, workspaceId, updateItem, createAsset, toast, t, onComplete]);

  return {
    queue,
    rejectedNames,
    isUploading,
    currentIndex,
    totalToUpload,
    addFiles,
    removeFile,
    upload,
    reset,
  };
};
