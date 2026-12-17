import { FileIcon, TrashIcon, TrayArrowUpIcon } from "@phosphor-icons/react";
import type { ChangeEvent, DragEvent } from "react";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  Button,
  Dialog,
  DialogContent,
  DialogContentWrapper,
  DialogFooter,
  DialogTitle,
  IconButton,
} from "@flow/components";
import { Icon } from "@flow/components/Icon";
import { ALLOWED_ASSET_IMPORT_EXTENSIONS } from "@flow/global-constants";
import { useAssetUploader } from "@flow/hooks";
import type { QueuedAsset } from "@flow/hooks/useAssetUploader";
import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";
import { formatFileSize } from "@flow/utils";

import { getIconFileType } from "./utils";

type Props = {
  open: boolean;
  workspaceId: string;
  onOpenChange: (open: boolean) => void;
};

const hasFiles = (e: DragEvent) =>
  Array.from(e.dataTransfer?.types ?? []).includes("Files");

const AssetUploadDialog: React.FC<Props> = ({
  open,
  workspaceId,
  onOpenChange,
}) => {
  const t = useT();
  const fileInputRef = useRef<HTMLInputElement>(null);
  // Counts nested dragenter/dragleave pairs, which fire for every child the
  // pointer crosses, so the highlight does not flicker.
  const dragDepth = useRef(0);
  const [isDragging, setIsDragging] = useState(false);

  const close = useCallback(() => onOpenChange(false), [onOpenChange]);

  const {
    queue,
    rejectedNames,
    isUploading,
    currentIndex,
    totalToUpload,
    addFiles,
    removeFile,
    upload,
    reset,
  } = useAssetUploader({ workspaceId, onComplete: close });

  // Closing stops an upload in progress and clears the list; files already
  // created stay. Only Cancel or the close button may stop an upload.
  const handleOpenChange = useCallback(
    (next: boolean, details?: { reason?: string }) => {
      if (
        !next &&
        isUploading &&
        (details?.reason === "outside-press" ||
          details?.reason === "escape-key" ||
          details?.reason === "focus-out")
      ) {
        return;
      }
      if (!next) {
        reset();
        dragDepth.current = 0;
        setIsDragging(false);
      }
      onOpenChange(next);
    },
    [isUploading, onOpenChange, reset],
  );

  // A file dropped beside the dialog would otherwise be opened by the browser
  // in place of the app.
  useEffect(() => {
    if (!open) return;
    const preventFileDrop = (e: globalThis.DragEvent) => {
      if (Array.from(e.dataTransfer?.types ?? []).includes("Files")) {
        e.preventDefault();
      }
    };
    window.addEventListener("dragover", preventFileDrop);
    window.addEventListener("drop", preventFileDrop);
    return () => {
      window.removeEventListener("dragover", preventFileDrop);
      window.removeEventListener("drop", preventFileDrop);
    };
  }, [open]);

  const handleBrowse = useCallback(() => fileInputRef.current?.click(), []);

  const handleInputChange = useCallback(
    (e: ChangeEvent<HTMLInputElement>) => {
      if (e.target.files?.length) addFiles(e.target.files);
      // Lets the same file be picked again after it is removed.
      e.target.value = "";
    },
    [addFiles],
  );

  const handleDragEnter = useCallback(
    (e: DragEvent<HTMLElement>) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      e.stopPropagation();
      dragDepth.current += 1;
      if (!isUploading) setIsDragging(true);
    },
    [isUploading],
  );

  const handleDragOver = useCallback(
    (e: DragEvent<HTMLElement>) => {
      if (!hasFiles(e)) return;
      // Without this the browser opens a dropped file in place of the app.
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = isUploading ? "none" : "copy";
    },
    [isUploading],
  );

  const handleDragLeave = useCallback((e: DragEvent<HTMLElement>) => {
    if (!hasFiles(e)) return;
    e.stopPropagation();
    dragDepth.current = Math.max(0, dragDepth.current - 1);
    if (dragDepth.current === 0) setIsDragging(false);
  }, []);

  const handleDrop = useCallback(
    (e: DragEvent<HTMLElement>) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      e.stopPropagation();
      dragDepth.current = 0;
      setIsDragging(false);
      if (!isUploading) addFiles(e.dataTransfer.files);
    },
    [addFiles, isUploading],
  );

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent
        size="xl"
        onDragEnter={handleDragEnter}
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onDrop={handleDrop}>
        <DialogTitle>{t("Asset Uploader")}</DialogTitle>
        <DialogContentWrapper className="min-h-[300px]">
          <button
            type="button"
            className={cn(
              "group flex w-full flex-col items-center gap-2 rounded-lg border-2 border-dashed px-4 py-8 text-center transition-colors",
              "hover:border-foreground/40 hover:bg-accent/30 disabled:cursor-not-allowed disabled:opacity-50",
              isDragging
                ? "border-foreground/60 bg-accent/50"
                : "border-foreground/25",
            )}
            disabled={isUploading}
            onClick={handleBrowse}>
            <TrayArrowUpIcon
              size={40}
              weight="light"
              className={cn(
                "transition-colors group-hover:text-foreground",
                isDragging ? "text-foreground" : "text-muted-foreground",
              )}
            />
            <span className="block text-sm dark:font-light">
              {t("Click or drag files to this area to upload")}
            </span>
            <span className="block text-xs text-muted-foreground">
              {t("Single or multiple file upload is supported")}
            </span>
          </button>
          {rejectedNames.length > 0 && (
            <p className="text-xs text-destructive" role="alert">
              {t(
                "These files were skipped because their type is not supported: {{names}}",
                { names: rejectedNames.join(", ") },
              )}
            </p>
          )}
          {queue.length > 0 && (
            <ul className="flex max-h-[300px] flex-col gap-2 overflow-y-auto">
              {queue.map((item) => (
                <QueuedFileRow
                  key={item.id}
                  item={item}
                  disabled={isUploading}
                  onRemove={removeFile}
                />
              ))}
            </ul>
          )}
        </DialogContentWrapper>
        <DialogFooter className="items-center">
          <p
            className="mr-auto text-xs text-muted-foreground"
            aria-live="polite">
            {isUploading &&
              t("Uploading {{current}} of {{total}}", {
                current: currentIndex,
                total: totalToUpload,
              })}
          </p>
          <Button variant="outline" onClick={() => handleOpenChange(false)}>
            {t("Cancel")}
          </Button>
          <Button disabled={!queue.length || isUploading} onClick={upload}>
            {t("Upload")}
          </Button>
        </DialogFooter>
        <input
          type="file"
          multiple
          accept={ALLOWED_ASSET_IMPORT_EXTENSIONS}
          ref={fileInputRef}
          onChange={handleInputChange}
          className="hidden"
          data-testid="asset-upload-input"
        />
      </DialogContent>
    </Dialog>
  );
};

const QueuedFileRow: React.FC<{
  item: QueuedAsset;
  disabled: boolean;
  onRemove: (id: string) => void;
}> = ({ item, disabled, onRemove }) => {
  const t = useT();
  const { file, status, percent, error } = item;
  const fileIcon = getIconFileType(file.name.split(".").pop()?.toLowerCase());

  return (
    <li className="flex items-center gap-3 rounded-lg border px-4 py-3">
      {fileIcon ? (
        <Icon icon={fileIcon} size={32} className="shrink-0 text-foreground" />
      ) : (
        <FileIcon
          size={32}
          weight="light"
          className="shrink-0 text-foreground"
        />
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <div className="flex items-baseline justify-between gap-2">
          <p className="truncate text-sm" title={file.name}>
            {file.name}
          </p>
          <p className="shrink-0 text-xs text-muted-foreground">
            {status === "uploading" && percent === 100
              ? `${t("Processing...")} · ${formatFileSize(file.size)}`
              : status === "uploading" && percent !== undefined
                ? `${percent}% · ${formatFileSize(file.size)}`
                : formatFileSize(file.size)}
          </p>
        </div>
        {status === "uploading" && (
          <div
            className="h-1.5 w-full overflow-hidden rounded-full bg-secondary"
            role="progressbar"
            aria-valuenow={percent ?? 0}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-label={file.name}>
            <div
              className="h-full rounded-full bg-primary transition-[width] duration-200 ease-out"
              style={{ width: `${percent ?? 0}%` }}
            />
          </div>
        )}
        {status === "failed" && error && (
          <p className="text-xs break-words text-destructive">{error}</p>
        )}
      </div>
      <IconButton
        size="icon"
        variant="ghost"
        tooltipText={t("Remove")}
        aria-label={t("Remove")}
        disabled={disabled}
        onClick={() => onRemove(item.id)}
        icon={<TrashIcon size={16} />}
      />
    </li>
  );
};

export { AssetUploadDialog };
