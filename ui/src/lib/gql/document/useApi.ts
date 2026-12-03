import { useToast } from "@flow/features/NotificationSystem/useToast";
import { useT } from "@flow/lib/i18n";
import type { RollbackProject, SaveSnapshot } from "@flow/types";

import { isVersionNotRebuildable } from "./errors";
import { useQueries } from "./useQueries";

export const useDocument = () => {
  const {
    useLatestProjectSnapshotQuery,
    useLatestProjectSnapshotOnceQuery,
    useProjectSnapshotQuery,
    useProjectHistoryQuery,
    useProjectSnapshotsQuery,
    fetchProjectNamedSnapshot,
    saveNamedSnapshotMutation,
    rollbackProjectMutation,
    snapshotSaveMutation,
    usePreviewSnapshot,
  } = useQueries();

  const { toast } = useToast();
  const t = useT();

  const useGetLatestProjectSnapshot = (projectId: string) => {
    const { data, ...rest } = useLatestProjectSnapshotQuery(projectId);
    return {
      projectDocument: data,
      ...rest,
    };
  };

  const useGetLatestProjectSnapshotOnce = (projectId: string) => {
    const { data, ...rest } = useLatestProjectSnapshotOnceQuery(projectId);
    return {
      projectDocument: data,
      ...rest,
    };
  };

  const useGetProjectSnapshot = (projectId: string, version: number) => {
    const { data, ...rest } = useProjectSnapshotQuery(projectId, version);
    return {
      projectSnapshot: data,
      ...rest,
    };
  };

  const useGetProjectHistory = (projectId: string) => {
    const { data, ...rest } = useProjectHistoryQuery(projectId);
    return {
      history: data,
      ...rest,
    };
  };

  const useGetProjectNamedSnapshots = (projectId: string) => {
    const { snapshots, ...rest } = useProjectSnapshotsQuery(projectId);
    return {
      snapshots,
      ...rest,
    };
  };

  // Snapshot state for preview and restore, addressed by snapshotNumber. Distinct
  // from useGetPreviewProjectSnapshot, which is keyed on the update-log clock.
  const useGetProjectNamedSnapshot = async (
    projectId: string,
    snapshotNumber: number,
  ) => await fetchProjectNamedSnapshot(projectId, snapshotNumber);

  const useSaveNamedSnapshot = async (projectId: string, label: string) =>
    await saveNamedSnapshotMutation.mutateAsync({ projectId, label });

  const useGetPreviewProjectSnapshot = async (
    projectId: string,
    version: number,
  ) => {
    const { mutateAsync, ...rest } = usePreviewSnapshot;
    try {
      const previewSnapshot = await mutateAsync({
        projectId,
        version,
      });

      return { previewSnapshot, refused: false, ...rest };
    } catch (err) {
      // A refusal is an answer about the entry, not a failure: the caller shows
      // it in place of the preview instead of treating the entry as empty.
      return {
        previewSnapshot: undefined,
        refused: isVersionNotRebuildable(err),
        ...rest,
      };
    }
  };

  const useRollbackProject = async (
    projectId: string,
    version: number,
  ): Promise<RollbackProject> => {
    const { mutateAsync, ...rest } = rollbackProjectMutation;
    try {
      const projectDocument = await mutateAsync({
        projectId,
        version,
      });

      toast({
        title: t("Project Rolled Back"),
        description: t(
          "Project has been successfully rolled back to version {{version}}.",
          { version },
        ),
      });

      return { projectDocument, ...rest };
    } catch (err) {
      toast(
        isVersionNotRebuildable(err)
          ? {
              title: t("This version can no longer be restored"),
              description: t("The project was left unchanged."),
              variant: "destructive",
            }
          : {
              title: t("Project Rollback Failed"),
              description: t("There was an error rolling back the project."),
              variant: "destructive",
            },
      );

      return { projectDocument: undefined, ...rest };
    }
  };

  const useSaveSnapshot = async (projectId: string): Promise<SaveSnapshot> => {
    const { mutateAsync, ...rest } = snapshotSaveMutation;
    let saved: boolean | undefined;
    try {
      saved = await mutateAsync({ projectId });
    } catch (_err) {
      saved = undefined;
    }

    // true: a version now holds the edits. false: the latest version already
    // did. No answer at all means the save failed.
    if (saved === undefined) {
      toast({
        title: t("Project failed to save"),
        description: t("There was an error saving the project."),
        variant: "destructive",
      });
      return { saveSnapshot: false, ...rest };
    }

    toast(
      saved
        ? { title: t("Saved as a new version") }
        : {
            title: t("No changes to save"),
            description: t("Everything is already in the latest version."),
          },
    );
    return { saveSnapshot: saved, ...rest };
  };

  return {
    useGetLatestProjectSnapshot,
    useGetLatestProjectSnapshotOnce,
    useGetProjectSnapshot,
    useGetProjectHistory,
    useGetProjectNamedSnapshots,
    useGetProjectNamedSnapshot,
    useSaveNamedSnapshot,
    useGetPreviewProjectSnapshot,
    useRollbackProject,
    useSaveSnapshot,
  };
};
