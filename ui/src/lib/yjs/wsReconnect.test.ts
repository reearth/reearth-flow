import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { manageReconnect, type ReconnectableProvider } from "./wsReconnect";

type Handler = (...args: any[]) => void;

const fakeProvider = () => {
  const handlers = new Map<string, Set<Handler>>();
  const provider = {
    shouldConnect: true,
    wsconnected: false,
    synced: false,
    params: { token: "old" } as Record<string, string>,
    connect: vi.fn(() => {
      provider.shouldConnect = true;
    }),
    disconnect: () => {
      provider.shouldConnect = false;
      provider.emit("connection-close", null);
    },
    on: (event: string, handler: Handler) => {
      if (!handlers.has(event)) handlers.set(event, new Set());
      handlers.get(event)?.add(handler);
    },
    off: (event: string, handler: Handler) => {
      handlers.get(event)?.delete(handler);
    },
    emit: (event: string, ...args: unknown[]) => {
      handlers.get(event)?.forEach((h) => h(...args));
    },
  };
  return provider satisfies ReconnectableProvider;
};

const setVisibility = (state: DocumentVisibilityState) => {
  Object.defineProperty(document, "visibilityState", {
    configurable: true,
    get: () => state,
  });
  document.dispatchEvent(new Event("visibilitychange"));
};

describe("manageReconnect", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    setVisibility("visible");
  });

  const setup = (maxAttempts = 2) => {
    const provider = fakeProvider();
    let token = 0;
    const getParams = vi.fn(async () => ({ token: `fresh-${++token}` }));
    const onStatus = vi.fn();
    const controller = manageReconnect({
      provider,
      getParams,
      onStatus,
      maxAttempts,
      delay: () => 100,
    });
    return { provider, getParams, onStatus, controller };
  };

  it("reconnects with fresh params instead of y-websocket's own retry", async () => {
    const { provider, onStatus } = setup();

    provider.emit("connection-close", {});
    expect(provider.shouldConnect).toBe(false);
    expect(onStatus).toHaveBeenLastCalledWith("reconnecting");

    await vi.advanceTimersByTimeAsync(100);
    expect(provider.params).toEqual({ token: "fresh-1" });
    expect(provider.connect).toHaveBeenCalledTimes(1);
  });

  it("gives up after the attempt limit and reports failure", async () => {
    const { provider, onStatus } = setup(2);

    for (let i = 0; i < 2; i++) {
      provider.emit("connection-close", {});
      await vi.advanceTimersByTimeAsync(100);
    }
    provider.emit("connection-close", {});

    expect(onStatus).toHaveBeenLastCalledWith("failed");
    expect(provider.connect).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(provider.connect).toHaveBeenCalledTimes(2);
  });

  it("resets the attempt count once a connection syncs", async () => {
    const { provider, onStatus } = setup(1);

    provider.emit("connection-close", {});
    await vi.advanceTimersByTimeAsync(100);
    provider.emit("sync", true);
    expect(onStatus).toHaveBeenLastCalledWith("connected");

    provider.emit("connection-close", {});
    expect(onStatus).toHaveBeenLastCalledWith("reconnecting");
  });

  it("ignores a deliberate disconnect", () => {
    const { provider, onStatus } = setup();

    provider.disconnect();

    expect(onStatus).not.toHaveBeenCalled();
  });

  it("retries after failure when the tab becomes visible again", async () => {
    const { provider, onStatus } = setup(0);

    setVisibility("hidden");
    provider.emit("connection-close", {});
    expect(onStatus).toHaveBeenLastCalledWith("failed");

    setVisibility("visible");
    expect(onStatus).toHaveBeenLastCalledWith("connecting");
    await vi.advanceTimersByTimeAsync(0);
    expect(provider.connect).toHaveBeenCalledTimes(1);
  });

  it("retries when the browser comes back online", async () => {
    const { provider } = setup(0);

    provider.emit("connection-close", {});
    window.dispatchEvent(new Event("online"));
    await vi.advanceTimersByTimeAsync(0);

    expect(provider.connect).toHaveBeenCalledTimes(1);
  });

  it("still connects when fetching fresh params fails", async () => {
    const { provider, getParams } = setup();
    getParams.mockRejectedValueOnce(new Error("login_required"));

    provider.emit("connection-close", {});
    await vi.advanceTimersByTimeAsync(100);

    expect(provider.params).toEqual({ token: "old" });
    expect(provider.connect).toHaveBeenCalledTimes(1);
  });

  it("does nothing after stop", async () => {
    const { provider, onStatus, controller } = setup();

    controller.stop();
    provider.emit("connection-close", {});
    window.dispatchEvent(new Event("online"));
    await vi.advanceTimersByTimeAsync(1000);

    expect(onStatus).not.toHaveBeenCalled();
    expect(provider.connect).not.toHaveBeenCalled();
  });
});
