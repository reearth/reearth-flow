import { CLIPBOARD_EXPIRATION_TIME } from "@flow/global-constants";
import type { AnyWorkflowVariable, JobStatus } from "@flow/types";

export type GeneralState = {
  clipboard: any | undefined;
};

export type SelectedIntermediateData = {
  nodeId: string;
  url: string;
  portName?: string;
  displayName?: string;
  /**
   * The engine's `[workflowPath.]nodeId.port`, which the API takes to name the
   * port. Missing on selections stored before it was; read it back out of
   * `url` for those.
   */
  fileId?: string;
};

export type AvailableIntermediateData = {
  nodeId: string;
  portName: string;
};

export type GraphSnapshot = {
  nodeHashes: Record<string, Record<string, string>>;
  nodeIds: Record<string, string[]>;
  edgeSignatures: Record<string, string[]>;
  subworkflowBridges: [string, string][];
};

export type JobState = {
  projectId: string;
  jobId: string;
  status?: JobStatus;
  variables?: AnyWorkflowVariable[];
  // The project's defaults when the run started, by variable id: what tells a
  // value the user set from one that was simply the default at the time.
  variableDefaults?: Record<string, unknown>;
  // Set when the run was started from a selected action rather than the start.
  startNodeId?: string;
  // Set when the run stopped at a selected action rather than running everything.
  endNodeId?: string;
  // The actions this run's workflow included, so a later run knows which of
  // its results it can reuse. Absent for runs started elsewhere.
  ranNodeIds?: string[];
  // Set when this is another user's run being viewed, to the name they go by.
  joinedUserName?: string;
  focusedIntermediateData?: string;
  selectedIntermediateData?: SelectedIntermediateData[]; // undefined = never touched, [] = user has selected/deselected
  availableIntermediateData?: AvailableIntermediateData[];
  graphSnapshot?: GraphSnapshot;
  // For a run started elsewhere: whether graphSnapshot comes from the workflow
  // the run ran, or, when that can't be read, from the canvas when it opened.
  baseline?: "run" | "unavailable";
  isRunStale?: boolean;
  staleNodeIds?: string[];
};

export type PreferencesState = {
  theme: string;
};

export type AppState = {
  [GENERAL_KEY]: GeneralState;
  [PREFERENCES_KEY]: PreferencesState;
};

export type InitialStateKeys = keyof AppState;

// Each project's debug runs are one record, so tabs open on different
// projects never write over each other's runs.
export type DebugRunsKey = `debugRuns:${string}`;

export const debugRunsKey = (projectId: string): DebugRunsKey =>
  `debugRuns:${projectId}`;

// The most runs by others a project keeps open, beyond the user's own.
export const MAX_OTHER_RUNS = 5;

export type DebugRunsState = {
  // The run this browser last started for the project.
  own?: JobState;
  // Runs started by others or elsewhere, opened here to look at, most
  // recently opened first.
  others: JobState[];
  // The run the canvas shows. Unset, or naming a run no longer kept, means `own`.
  activeJobId?: string;
};

export type StoreKey = InitialStateKeys | DebugRunsKey;

export type StoreValue<K extends StoreKey> = K extends InitialStateKeys
  ? AppState[K]
  : DebugRunsState;

const DB_NAME = window.REEARTH_CONFIG?.brandName || "ReEarthFlowDB";
const DB_VERSION = 1;

export const STORE_NAME = "appState";

const GENERAL_KEY = "general";
const PREFERENCES_KEY = "preferences";
// Where every project's debug run used to share one `{ jobs: [] }` record.
const LEGACY_SHARED_DEBUG_RUN_KEY = "debugRun";
// Where each project's one debug run used to be kept, before others' runs were.
const LEGACY_DEBUG_RUN_PREFIX = "debugRun:";

const initialState: AppState = {
  [GENERAL_KEY]: {
    clipboard: undefined,
  },
  [PREFERENCES_KEY]: {
    theme: "dark",
  },
};

let dbPromise: Promise<IDBDatabase> | undefined;

// One connection per tab, opened on first use and reused after that.
export function openDatabase(): Promise<IDBDatabase> {
  dbPromise ??= connect().catch((err) => {
    dbPromise = undefined;
    throw err;
  });
  return dbPromise;
}

function connect(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);

    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME);
      }
    };

    request.onsuccess = () => {
      const db = request.result;
      // Step aside for a newer version of the app, which can't upgrade the
      // database while this tab holds it open.
      db.onversionchange = () => {
        db.close();
        dbPromise = undefined;
      };
      db.onclose = () => {
        dbPromise = undefined;
      };
      prepare(db).then(() => resolve(db), reject);
    };

    request.onerror = () => reject(request.error);
  });
}

// Fills in missing defaults, clears an expired clipboard, and moves debug runs
// kept in older layouts into each project's debug runs record.
function prepare(db: IDBDatabase): Promise<void> {
  return new Promise((resolve, reject) => {
    const transaction = db.transaction(STORE_NAME, "readwrite");
    const store = transaction.objectStore(STORE_NAME);

    for (const key of Object.keys(initialState) as InitialStateKeys[]) {
      const request = store.get(key);
      request.onsuccess = () => {
        if (!request.result) {
          store.put(initialState[key], key);
        } else if (key === GENERAL_KEY && isClipboardExpired(request.result)) {
          store.put({ ...request.result, clipboard: undefined }, key);
        }
      };
    }

    // The first run found for a project wins, and a project that already has a
    // debug runs record keeps it.
    const claimed = new Set<string>();
    const moveRun = (job: JobState | undefined) => {
      if (!job?.projectId || !job.jobId || claimed.has(job.projectId)) return;
      claimed.add(job.projectId);
      const key = debugRunsKey(job.projectId);
      const existing = store.getKey(key);
      existing.onsuccess = () => {
        if (existing.result !== undefined) return;
        const state: DebugRunsState = job.joinedUserName
          ? { others: [job], activeJobId: job.jobId }
          : { own: job, others: [] };
        store.put(state, key);
      };
    };

    const keys = store.getAllKeys();
    keys.onsuccess = () => {
      const perProject = keys.result.filter(
        (key): key is string =>
          typeof key === "string" && key.startsWith(LEGACY_DEBUG_RUN_PREFIX),
      );
      // Per-project records were written after the shared one, so they go first.
      for (const key of perProject) {
        const request = store.get(key);
        request.onsuccess = () => moveRun(request.result);
        store.delete(key);
      }

      const shared = store.get(LEGACY_SHARED_DEBUG_RUN_KEY);
      shared.onsuccess = () => {
        if (!shared.result) return;
        const jobs: JobState[] = Array.isArray(shared.result.jobs)
          ? shared.result.jobs
          : [];
        jobs.forEach(moveRun);
        store.delete(LEGACY_SHARED_DEBUG_RUN_KEY);
      };
    };

    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () => reject(transaction.error);
  });
}

function isClipboardExpired(state: GeneralState): boolean {
  return (
    !!state.clipboard?.copiedAt &&
    Date.now() - state.clipboard.copiedAt > CLIPBOARD_EXPIRATION_TIME
  );
}

export async function readStoredValue<K extends StoreKey>(
  key: K,
): Promise<StoreValue<K> | undefined> {
  const db = await openDatabase();
  return new Promise((resolve, reject) => {
    const request = db
      .transaction(STORE_NAME, "readonly")
      .objectStore(STORE_NAME)
      .get(key);
    request.onsuccess = () => resolve(request.result ?? undefined);
    request.onerror = () => reject(request.error);
  });
}

/**
 * Reads, updates and writes the record in one transaction, so a write from
 * another tab can't land in between and be lost. `update` must be synchronous,
 * returning `undefined` deletes the record, and returning `prev` writes nothing.
 */
export async function updateStoredValue<K extends StoreKey>(
  key: K,
  update: (prev: StoreValue<K> | undefined) => StoreValue<K> | undefined,
): Promise<StoreValue<K> | undefined> {
  const db = await openDatabase();
  const { value, changed } = await new Promise<{
    value: StoreValue<K> | undefined;
    changed: boolean;
  }>((resolve, reject) => {
    const transaction = db.transaction(STORE_NAME, "readwrite");
    const store = transaction.objectStore(STORE_NAME);
    let value: StoreValue<K> | undefined;
    let changed = false;

    const request = store.get(key);
    request.onsuccess = () => {
      const prev: StoreValue<K> | undefined = request.result ?? undefined;
      try {
        value = update(prev);
      } catch (err) {
        transaction.abort();
        reject(err);
        return;
      }
      if (value === prev) return;
      changed = true;
      if (value === undefined) {
        store.delete(key);
      } else {
        store.put(value, key);
      }
    };

    transaction.oncomplete = () => resolve({ value, changed });
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () => reject(transaction.error);
  });

  if (changed) {
    publish(key, value);
    channel?.postMessage({ key });
  }
  return value;
}

type Subscriber = (value: unknown) => void;

const subscribers = new Map<string, Set<Subscriber>>();

function publish(key: string, value: unknown) {
  subscribers.get(key)?.forEach((callback) => callback(value));
}

export function subscribeToStoredValue<K extends StoreKey>(
  key: K,
  callback: (value: StoreValue<K> | undefined) => void,
): () => void {
  const callbacks = subscribers.get(key) ?? new Set<Subscriber>();
  subscribers.set(key, callbacks);
  const subscriber = callback as Subscriber;
  callbacks.add(subscriber);
  return () => {
    callbacks.delete(subscriber);
    if (!callbacks.size) subscribers.delete(key);
  };
}

// Tells this browser's other tabs which record changed. They read it back from
// the database rather than take a value from the message, since messages from
// different tabs can arrive out of order.
const channel =
  typeof BroadcastChannel === "undefined"
    ? undefined
    : new BroadcastChannel(`${DB_NAME}-${STORE_NAME}`);

channel?.addEventListener("message", (event: MessageEvent) => {
  const key = event.data?.key;
  if (typeof key !== "string" || !subscribers.has(key)) return;
  readStoredValue(key as StoreKey)
    .then((value) => publish(key, value))
    .catch((err) => console.error(err));
});
