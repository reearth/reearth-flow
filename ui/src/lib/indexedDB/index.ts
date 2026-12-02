import { useCallback, useEffect, useState } from "react";

import type {
  AppState,
  InitialStateKeys,
  JobState,
  StoreKey,
  StoreValue,
} from "@flow/stores";
import {
  debugRunKey,
  readStoredValue,
  subscribeToStoredValue,
  updateStoredValue,
} from "@flow/stores";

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
 * The project's debug run, as this browser last saved it. `updateDebugJob`
 * receives the stored run (not this tab's copy of it), and returning
 * `undefined` clears it.
 */
export function useDebugRunJob(projectId: string | undefined) {
  const key = projectId ? debugRunKey(projectId) : undefined;
  const { value, loaded } = useStoredValue(key);

  const updateDebugJob = useCallback(
    async (update: (prev: JobState | undefined) => JobState | undefined) => {
      if (!key) return;
      await updateStoredValue(key, update);
    },
    [key],
  );

  return { debugJob: value, loaded, updateDebugJob };
}
