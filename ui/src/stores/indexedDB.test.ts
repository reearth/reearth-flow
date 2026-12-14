import { IDBFactory } from "fake-indexeddb";
import { beforeEach, describe, expect, test, vi } from "vitest";

import type { DebugRunsState, JobState } from "./indexedDB";

const CHANNEL_NAME = "ReEarthFlowDB-appState";

const job = (projectId: string, jobId: string): JobState => ({
  projectId,
  jobId,
  status: "running",
});

const own = (run: JobState): DebugRunsState => ({ own: run, others: [] });

// Each test gets an empty database and a fresh copy of the module, as a newly
// opened tab would.
async function load() {
  vi.resetModules();
  return import("./indexedDB");
}

function seed(entries: Record<string, unknown>) {
  return new Promise<void>((resolve, reject) => {
    const request = indexedDB.open("ReEarthFlowDB", 1);
    request.onupgradeneeded = () =>
      request.result.createObjectStore("appState");
    request.onsuccess = () => {
      const db = request.result;
      const transaction = db.transaction("appState", "readwrite");
      for (const [key, value] of Object.entries(entries)) {
        transaction.objectStore("appState").put(value, key);
      }
      transaction.oncomplete = () => {
        db.close();
        resolve();
      };
      transaction.onerror = () => reject(transaction.error);
    };
    request.onerror = () => reject(request.error);
  });
}

describe("debug run storage", () => {
  beforeEach(() => {
    globalThis.indexedDB = new IDBFactory();
  });

  test("keeps each project's run in its own record", async () => {
    const store = await load();

    await store.updateStoredValue(store.debugRunsKey("a"), () =>
      own(job("a", "1")),
    );
    await store.updateStoredValue(store.debugRunsKey("b"), () =>
      own(job("b", "2")),
    );

    expect(await store.readStoredValue(store.debugRunsKey("a"))).toEqual(
      own(job("a", "1")),
    );
    expect(await store.readStoredValue(store.debugRunsKey("b"))).toEqual(
      own(job("b", "2")),
    );
  });

  test("applies updates from two tabs to the same record without losing any", async () => {
    const tabA = await load();
    const tabB = await load();
    const key = tabA.debugRunsKey("a");
    await tabA.updateStoredValue(key, () =>
      own({ ...job("a", "1"), staleNodeIds: [] }),
    );

    await Promise.all(
      ["n1", "n2", "n3", "n4"].map((nodeId, i) =>
        (i % 2 ? tabB : tabA).updateStoredValue(
          key,
          (prev) =>
            prev?.own &&
            own({
              ...prev.own,
              staleNodeIds: [...(prev.own.staleNodeIds ?? []), nodeId],
            }),
        ),
      ),
    );

    const stored = await tabA.readStoredValue(key);
    expect(stored?.own?.staleNodeIds?.slice().sort()).toEqual([
      "n1",
      "n2",
      "n3",
      "n4",
    ]);
  });

  test("deletes the record when the update returns undefined", async () => {
    const store = await load();
    const key = store.debugRunsKey("a");
    await store.updateStoredValue(key, () => own(job("a", "1")));

    await store.updateStoredValue(key, () => undefined);

    expect(await store.readStoredValue(key)).toBeUndefined();
  });

  test("writes and announces nothing when the update returns the stored value", async () => {
    const store = await load();
    const key = store.debugRunsKey("a");
    await store.updateStoredValue(key, () => own(job("a", "1")));
    const callback = vi.fn();
    const unsubscribe = store.subscribeToStoredValue(key, callback);

    await store.updateStoredValue(key, (prev) => prev);
    await store.updateStoredValue(store.debugRunsKey("b"), (prev) => prev);

    expect(callback).not.toHaveBeenCalled();
    expect(
      await store.readStoredValue(store.debugRunsKey("b")),
    ).toBeUndefined();
    unsubscribe();
  });

  test("moves runs from older layouts into each project's debug runs record", async () => {
    await seed({
      debugRun: {
        jobs: [
          job("a", "shared-a"),
          job("b", "shared-b"),
          job("c", "shared-c"),
        ],
      },
      "debugRun:b": job("b", "per-project-b"),
      "debugRun:c": { ...job("c", "joined-c"), joinedUserName: "Aiko" },
      "debugRuns:a": own(job("a", "current-a")),
    });
    const store = await load();

    await store.openDatabase();

    // A project that already has a debug runs record keeps it.
    expect(await store.readStoredValue(store.debugRunsKey("a"))).toEqual(
      own(job("a", "current-a")),
    );
    // A per-project record is newer than the shared one.
    expect(await store.readStoredValue(store.debugRunsKey("b"))).toEqual(
      own(job("b", "per-project-b")),
    );
    // Someone else's run that was being viewed stays shown, but not as the user's own.
    expect(await store.readStoredValue(store.debugRunsKey("c"))).toEqual({
      others: [{ ...job("c", "joined-c"), joinedUserName: "Aiko" }],
      activeJobId: "joined-c",
    });
    for (const legacy of ["debugRun", "debugRun:b", "debugRun:c"]) {
      expect(
        await store.readStoredValue(legacy as `debugRuns:${string}`),
      ).toBeUndefined();
    }
  });

  test("tells other tabs which record changed", async () => {
    const store = await load();
    const otherTab = new BroadcastChannel(CHANNEL_NAME);
    const received = new Promise<unknown>((resolve) => {
      otherTab.onmessage = (event) => resolve(event.data);
    });

    await store.updateStoredValue(store.debugRunsKey("a"), () =>
      own(job("a", "1")),
    );

    expect(await received).toEqual({ key: "debugRuns:a" });
    otherTab.close();
  });

  test("re-reads a record when another tab changes it", async () => {
    const store = await load();
    const key = store.debugRunsKey("a");
    const seen = new Promise<unknown>((resolve) => {
      const unsubscribe = store.subscribeToStoredValue(key, (value) => {
        unsubscribe();
        resolve(value);
      });
    });

    // Another tab writes straight to the database, then announces it.
    await seed({ [key]: own(job("a", "from-other-tab")) });
    const otherTab = new BroadcastChannel(CHANNEL_NAME);
    otherTab.postMessage({ key });

    expect(await seen).toEqual(own(job("a", "from-other-tab")));
    otherTab.close();
  });
});
