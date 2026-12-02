import { IDBFactory } from "fake-indexeddb";
import { beforeEach, describe, expect, test, vi } from "vitest";

import type { JobState } from "./indexedDB";

const CHANNEL_NAME = "ReEarthFlowDB-appState";

const job = (projectId: string, jobId: string): JobState => ({
  projectId,
  jobId,
  status: "running",
});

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

    await store.updateStoredValue(store.debugRunKey("a"), () => job("a", "1"));
    await store.updateStoredValue(store.debugRunKey("b"), () => job("b", "2"));

    expect(await store.readStoredValue(store.debugRunKey("a"))).toEqual(
      job("a", "1"),
    );
    expect(await store.readStoredValue(store.debugRunKey("b"))).toEqual(
      job("b", "2"),
    );
  });

  test("applies updates from two tabs to the same record without losing any", async () => {
    const tabA = await load();
    const tabB = await load();
    const key = tabA.debugRunKey("a");
    await tabA.updateStoredValue(key, () => ({
      ...job("a", "1"),
      staleNodeIds: [],
    }));

    await Promise.all(
      ["n1", "n2", "n3", "n4"].map((nodeId, i) =>
        (i % 2 ? tabB : tabA).updateStoredValue(
          key,
          (prev) =>
            prev && {
              ...prev,
              staleNodeIds: [...(prev.staleNodeIds ?? []), nodeId],
            },
        ),
      ),
    );

    const stored = await tabA.readStoredValue(key);
    expect(stored?.staleNodeIds?.slice().sort()).toEqual([
      "n1",
      "n2",
      "n3",
      "n4",
    ]);
  });

  test("deletes the record when the update returns undefined", async () => {
    const store = await load();
    const key = store.debugRunKey("a");
    await store.updateStoredValue(key, () => job("a", "1"));

    await store.updateStoredValue(key, () => undefined);

    expect(await store.readStoredValue(key)).toBeUndefined();
  });

  test("writes and announces nothing when the update returns the stored value", async () => {
    const store = await load();
    const key = store.debugRunKey("a");
    await store.updateStoredValue(key, () => job("a", "1"));
    const callback = vi.fn();
    const unsubscribe = store.subscribeToStoredValue(key, callback);

    await store.updateStoredValue(key, (prev) => prev);
    await store.updateStoredValue(store.debugRunKey("b"), (prev) => prev);

    expect(callback).not.toHaveBeenCalled();
    expect(await store.readStoredValue(store.debugRunKey("b"))).toBeUndefined();
    unsubscribe();
  });

  test("splits the old shared record into one record per project", async () => {
    await seed({
      debugRun: { jobs: [job("a", "old-a"), job("b", "old-b")] },
      "debugRun:b": job("b", "newer-b"),
    });
    const store = await load();

    await store.openDatabase();

    expect(await store.readStoredValue(store.debugRunKey("a"))).toEqual(
      job("a", "old-a"),
    );
    // A run already saved under the new key is newer than the old record's.
    expect(await store.readStoredValue(store.debugRunKey("b"))).toEqual(
      job("b", "newer-b"),
    );
    expect(
      await store.readStoredValue("debugRun" as `debugRun:${string}`),
    ).toBeUndefined();
  });

  test("tells other tabs which record changed", async () => {
    const store = await load();
    const otherTab = new BroadcastChannel(CHANNEL_NAME);
    const received = new Promise<unknown>((resolve) => {
      otherTab.onmessage = (event) => resolve(event.data);
    });

    await store.updateStoredValue(store.debugRunKey("a"), () => job("a", "1"));

    expect(await received).toEqual({ key: "debugRun:a" });
    otherTab.close();
  });

  test("re-reads a record when another tab changes it", async () => {
    const store = await load();
    const key = store.debugRunKey("a");
    const seen = new Promise<unknown>((resolve) => {
      const unsubscribe = store.subscribeToStoredValue(key, (value) => {
        unsubscribe();
        resolve(value);
      });
    });

    // Another tab writes straight to the database, then announces it.
    await seed({ [key]: job("a", "from-other-tab") });
    const otherTab = new BroadcastChannel(CHANNEL_NAME);
    otherTab.postMessage({ key });

    expect(await seen).toEqual(job("a", "from-other-tab"));
    otherTab.close();
  });
});
