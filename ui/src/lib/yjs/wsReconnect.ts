export type WsConnectionStatus =
  "connecting" | "connected" | "reconnecting" | "failed";

export const MAX_RECONNECT_ATTEMPTS = 5;

export const reconnectDelay = (attempt: number) =>
  Math.min(2 ** (attempt - 1) * 1000, 10_000);

type ObservableEvent = "connection-close" | "sync";

export type ReconnectableProvider = {
  shouldConnect: boolean;
  wsconnected: boolean;
  synced: boolean;
  params: Record<string, string>;
  connect: () => void;
  on: (event: ObservableEvent, handler: (...args: any[]) => void) => void;
  off: (event: ObservableEvent, handler: (...args: any[]) => void) => void;
};

// y-websocket retries forever with the params it was built with, so an expired
// token is reused. This owns the retries: fresh params each time, capped.
export const manageReconnect = ({
  provider,
  getParams,
  onStatus,
  maxAttempts = MAX_RECONNECT_ATTEMPTS,
  delay = reconnectDelay,
}: {
  provider: ReconnectableProvider;
  getParams: () => Promise<Record<string, string>>;
  onStatus: (status: WsConnectionStatus) => void;
  maxAttempts?: number;
  delay?: (attempt: number) => number;
}) => {
  let attempts = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;

  const connectWithFreshParams = async () => {
    provider.params = await getParams().catch(() => provider.params);
    if (stopped) return;
    provider.connect();
  };

  const handleClose = () => {
    // `disconnect()` clears `shouldConnect` before closing: a deliberate close.
    if (stopped || !provider.shouldConnect) return;
    // Keeps y-websocket's own scheduled retry from running.
    provider.shouldConnect = false;
    clearTimeout(timer);

    if (attempts >= maxAttempts) {
      onStatus("failed");
      return;
    }
    attempts++;
    onStatus("reconnecting");
    timer = setTimeout(connectWithFreshParams, delay(attempts));
  };

  const handleSync = (isSynced: boolean) => {
    if (!isSynced) return;
    attempts = 0;
    onStatus("connected");
  };

  const retry = () => {
    if (stopped || provider.wsconnected) return;
    clearTimeout(timer);
    attempts = 0;
    onStatus("connecting");
    connectWithFreshParams();
  };

  const handleVisible = () => {
    if (document.visibilityState === "visible" && !provider.synced) retry();
  };

  provider.on("connection-close", handleClose);
  provider.on("sync", handleSync);
  document.addEventListener("visibilitychange", handleVisible);
  window.addEventListener("online", retry);

  const stop = () => {
    stopped = true;
    clearTimeout(timer);
    provider.off("connection-close", handleClose);
    provider.off("sync", handleSync);
    document.removeEventListener("visibilitychange", handleVisible);
    window.removeEventListener("online", retry);
  };

  return { retry, stop };
};
