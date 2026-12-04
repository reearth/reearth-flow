import { useCallback, useEffect, useMemo, useState } from "react";

import type {
  AppState,
  DebugRunsState,
  InitialStateKeys,
  JobState,
  StoreKey,
  StoreValue,
} from "@flow/stores";
import {
  debugRunsKey,
  readStoredValue,
  subscribeToStoredValue,
  updateStoredValue,
} from "@flow/stores";

import {
  activeRun,
  openRun,
  setOwnRun,
  showRun,
  updateActiveRun,
  updateRunById,
} from "./debugRuns";

type Loaded<K extends StoreKey> = {
  key: K | undefined;
  value: StoreValue<K> | undefined;
  loaded: boolean;
  error: Error | null;
};

// Follows one record, including writes made to it in other tabs.
function useStoredValue<K extends StoreKey>(key: K | undefined) {
  const [state, setState] = useState<Loaded<K>>({
    key,
    value: undefined,
    loaded: false,
    error: null,
  });

  useEffect(() => {
    if (!key) return;
    let active = true;

    const unsubscribe = subscribeToStoredValue(key, (value) => {
      if (active) setState({ key, value, loaded: true, error: null });
    });

    readStoredValue(key)
      .then((value) => {
        if (active) setState({ key, value, loaded: true, error: null });
      })
      .catch((err) => {
        if (active) {
          setState({
            key,
            value: undefined,
            loaded: true,
            error: err instanceof Error ? err : new Error(String(err)),
          });
        }
      });

    return () => {
      active = false;
      unsubscribe();
    };
  }, [key]);

  // A record loaded for the previous key never shows under the current one.
  return state.key === key
    ? state
    : { key, value: undefined, loaded: false, error: null };
}

export function useIndexedDB<T extends InitialStateKeys>(
  key: T,
): {
  value: AppState[T] | null;
  loading: boolean;
  error: Error | null;
  updateValue: (
    newValueOrUpdater:
      Partial<AppState[T]> | ((prevState: AppState[T]) => AppState[T]),
  ) => Promise<void>;
} {
  const { value, loaded, error } = useStoredValue<T>(key);

  const updateValue = useCallback(
    async (
      newValueOrUpdater:
        Partial<AppState[T]> | ((prevState: AppState[T]) => AppState[T]),
    ) => {
      await updateStoredValue<InitialStateKeys>(key, (prev) => {
        const current = (prev ?? {}) as AppState[T];
        return typeof newValueOrUpdater === "function"
          ? newValueOrUpdater(current)
          : { ...current, ...newValueOrUpdater };
      });
    },
    [key],
  );

  return {
    value: (value as AppState[T] | undefined) ?? null,
    loading: !loaded,
    error,
    updateValue,
  };
}

/**
 * The debug run the canvas shows for the project, as this browser last saved
 * it. `updateDebugJob` receives that stored run (not this tab's copy of it),
 * and returning `undefined` closes it.
 */
export function useDebugRunJob(projectId: string | undefined) {
  const key = projectId ? debugRunsKey(projectId) : undefined;
  const { value, loaded } = useStoredValue(key);

  const updateDebugJob = useCallback(
    async (update: (prev: JobState | undefined) => JobState | undefined) => {
      if (!key) return;
      await updateStoredValue(key, (prev) => updateActiveRun(prev, update));
    },
    [key],
  );

  return { debugJob: activeRun(value), loaded, updateDebugJob };
}

const NO_RUNS: JobState[] = [];

/**
 * Every debug run this browser keeps for the project: the user's own and the
 * ones opened to look at, with which of them the canvas shows.
 */
export function useDebugRuns(projectId: string | undefined) {
  const key = projectId ? debugRunsKey(projectId) : undefined;
  const { value, loaded } = useStoredValue(key);

  const update = useCallback(
    async (
      transition: (
        prev: DebugRunsState | undefined,
      ) => DebugRunsState | undefined,
    ) => {
      if (!key) return;
      await updateStoredValue(key, transition);
    },
    [key],
  );

  const actions = useMemo(
    () => ({
      setOwnRun: (job: JobState) => update((prev) => setOwnRun(prev, job)),
      openRun: (job: JobState) => update((prev) => openRun(prev, job)),
      showRun: (jobId: string | undefined) =>
        update((prev) => showRun(prev, jobId)),
      updateRun: (jobId: string, patch: (prev: JobState) => JobState) =>
        update((prev) => updateRunById(prev, jobId, patch)),
    }),
    [update],
  );

  return {
    ownRun: value?.own,
    otherRuns: value?.others ?? NO_RUNS,
    activeJobId: activeRun(value)?.jobId,
    loaded,
    ...actions,
  };
}
