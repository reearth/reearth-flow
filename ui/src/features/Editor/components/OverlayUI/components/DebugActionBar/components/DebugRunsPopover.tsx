import { BinocularsIcon, CheckIcon } from "@phosphor-icons/react";
import { useEffect, useMemo } from "react";

import {
  IconButton,
  Popover,
  PopoverContent,
  PopoverTrigger,
  PresenceAvatar,
  ScrollArea,
} from "@flow/components";
import useJobStarter from "@flow/features/WorkspaceJobs/useJobStarter";
import { useUser } from "@flow/lib/gql";
import { useJob } from "@flow/lib/gql/job";
import { useT } from "@flow/lib/i18n";
import { useDebugRuns } from "@flow/lib/indexedDB";
import { cn } from "@flow/lib/utils";
import { useCurrentProject } from "@flow/stores";
import type { AwarenessUser } from "@flow/types";
import { getJobStatusLabel } from "@flow/utils";

import { toDebugRunRows } from "./debugRunRows";
import type { DebugRunRow } from "./debugRunRows";
import { statusDotClass } from "./statusDotClass";

type Props = {
  activeUsersDebugRuns?: AwarenessUser[];
  showPopover: string | undefined;
  onShowDebugRunsPopover: () => void;
  onPopoverClose: () => void;
  onDebugRunOpen?: (jobId: string, userName?: string) => Promise<void>;
  onDebugRunShow?: (jobId: string | undefined) => Promise<void>;
};

const DebugRunsPopover: React.FC<Props> = ({
  activeUsersDebugRuns,
  showPopover,
  onShowDebugRunsPopover,
  onPopoverClose,
  onDebugRunOpen,
  onDebugRunShow,
}) => {
  const t = useT();
  const open = showPopover === "debugRuns";
  const [currentProject] = useCurrentProject();
  const { ownRun, otherRuns, activeJobId } = useDebugRuns(currentProject?.id);
  const { useGetRecentDebugRuns } = useJob();
  const { recentDebugRuns, refetch } = useGetRecentDebugRuns(
    currentProject?.id,
    open,
  );
  const { useGetMe } = useUser();
  const { me } = useGetMe();
  const { runBy } = useJobStarter();

  const liveJobIds = (activeUsersDebugRuns ?? [])
    .map((user) => user.debugRun?.jobId)
    .join();

  // A collaborator starting a run while the list is open adds it to the list.
  useEffect(() => {
    if (open) refetch();
  }, [open, liveJobIds, refetch]);

  const rows = useMemo(
    () =>
      toDebugRunRows({
        ownRun,
        otherRuns,
        shownJobId: activeJobId,
        liveRuns: activeUsersDebugRuns ?? [],
        recentRuns: recentDebugRuns ?? [],
        meId: me?.id,
        runBy,
      }),
    [
      ownRun,
      otherRuns,
      activeJobId,
      activeUsersDebugRuns,
      recentDebugRuns,
      me?.id,
      runBy,
    ],
  );

  const collaboratorRunning = activeUsersDebugRuns?.some(
    (user) =>
      user.debugRun?.status === "running" || user.debugRun?.status === "queued",
  );

  const handleSelect = async (row: DebugRunRow) => {
    onPopoverClose();
    if (row.isShown) return;
    if (row.isOwn) {
      await onDebugRunShow?.(undefined);
    } else {
      await onDebugRunOpen?.(
        row.jobId,
        row.byMe ? undefined : row.runner?.name,
      );
    }
  };

  return (
    <Popover
      open={open}
      onOpenChange={(isOpen) => {
        if (!isOpen) onPopoverClose();
      }}>
      <PopoverTrigger
        nativeButton={false}
        render={
          <div className="relative">
            {collaboratorRunning && (
              <div className="absolute top-1.5 right-0.5 h-2 w-2 shrink-0 items-center justify-center rounded-full bg-green-400" />
            )}
            <IconButton
              className="shrink-0"
              disabled={!currentProject}
              tooltipText={t("Debug Runs")}
              tooltipOffset={6}
              icon={<BinocularsIcon weight="thin" size={18} />}
              onClick={onShowDebugRunsPopover}
            />
          </div>
        }
      />
      <PopoverContent
        sideOffset={8}
        collisionPadding={5}
        className="w-80 bg-primary/50 backdrop-blur">
        {open && (
          <div className="flex flex-col gap-2 p-4">
            <h4 className="text-md flex items-center gap-2 leading-none tracking-tight dark:font-thin">
              <BinocularsIcon weight="thin" size={18} />
              {t("Debug Runs")}
            </h4>
            <p className="text-xs text-muted-foreground">
              {t(
                "Choose a run to show its results on the canvas. Your own run is kept while you look at others.",
              )}
            </p>
            {rows.length === 0 ? (
              <p className="py-2 text-sm text-muted-foreground">
                {t("No debug runs in the last 24 hours.")}
              </p>
            ) : (
              <ScrollArea>
                <div className="flex max-h-[300px] flex-col gap-1">
                  {rows.map((row) => (
                    <DebugRunRowItem
                      key={row.jobId}
                      row={row}
                      me={me}
                      onSelect={() => handleSelect(row)}
                    />
                  ))}
                </div>
              </ScrollArea>
            )}
          </div>
        )}
      </PopoverContent>
    </Popover>
  );
};

const DebugRunRowItem: React.FC<{
  row: DebugRunRow;
  me?: { name: string; photoURL?: string };
  onSelect: () => void;
}> = ({ row, me, onSelect }) => {
  const t = useT();
  const name = row.isOwn
    ? t("Your run")
    : row.byMe
      ? t("Your earlier run")
      : (row.runner?.name ?? t("Unknown user"));
  const avatar = row.byMe
    ? { userName: me?.name || "?", photoURL: me?.photoURL, color: "" }
    : {
        userName: row.runner?.name || "?",
        photoURL: row.runner?.photoURL,
        color: row.runner?.color ?? "",
      };

  return (
    <button
      type="button"
      className={cn(
        "flex w-full items-center gap-2 rounded-lg p-1 text-left hover:bg-primary",
        row.isShown && "bg-primary/60",
      )}
      aria-current={row.isShown}
      onClick={onSelect}>
      <PresenceAvatar user={avatar} size="md" />
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm dark:font-light">{name}</span>
        <div className="flex items-center gap-1.5 text-sm opacity-55 dark:font-light">
          <div
            className={cn(
              "size-2.5 shrink-0 rounded-full",
              statusDotClass(row.status),
            )}
          />
          <span>{getJobStatusLabel(row.status, t)}</span>
          {row.startedAt && <span>· {timeAgo(row.startedAt, t)}</span>}
        </div>
      </div>
      {row.isShown && (
        <span className="flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
          <CheckIcon size={12} />
          {t("Showing")}
        </span>
      )}
    </button>
  );
};

function timeAgo(startedAt: number, t: ReturnType<typeof useT>) {
  const elapsed = Math.max(0, Date.now() - startedAt);
  if (elapsed < 60000) return t("just now");
  if (elapsed < 3600000) {
    return t("{{minutes}}m ago", { minutes: Math.floor(elapsed / 60000) });
  }
  return t("{{hours}}h ago", { hours: Math.floor(elapsed / 3600000) });
}

export default DebugRunsPopover;
