import { ArrowClockwiseIcon, WifiSlashIcon } from "@phosphor-icons/react";

import { Button, FlowLogo } from "@flow/components";
import { useT } from "@flow/lib/i18n";
import type { WsConnectionStatus } from "@flow/lib/yjs/wsReconnect";

type Props = {
  status: WsConnectionStatus;
  onRetry: () => void;
};

export const ConnectionFailedPage: React.FC<Pick<Props, "onRetry">> = ({
  onRetry,
}) => {
  const t = useT();
  return (
    <div className="flex h-screen items-center justify-center">
      <div className="flex max-w-md flex-col items-center gap-8 text-center">
        <FlowLogo className="size-[75px]" />
        <div className="flex flex-col gap-2">
          <p className="text-lg dark:font-extralight">
            {t("Could not connect to the project")}
          </p>
          <p className="text-sm text-muted-foreground dark:font-extralight">
            {t(
              "Check your network connection and try again. If the problem continues, reload the page.",
            )}
          </p>
        </div>
        <div className="flex gap-2">
          <Button onClick={onRetry}>{t("Try again")}</Button>
          <Button variant="outline" onClick={() => window.location.reload()}>
            {t("Reload")}
          </Button>
        </div>
      </div>
    </div>
  );
};

export const ConnectionBanner: React.FC<Props> = ({ status, onRetry }) => {
  const t = useT();
  if (status !== "reconnecting" && status !== "failed") return null;

  return (
    <div
      role="status"
      className="fixed top-4 left-1/2 z-50 flex -translate-x-1/2 items-center gap-3 rounded-xl border bg-secondary/90 px-4 py-2 text-sm shadow-md backdrop-blur-xs">
      {status === "reconnecting" ? (
        <>
          <ArrowClockwiseIcon className="size-4 animate-spin" />
          <span className="dark:font-extralight">
            {t("Connection lost. Reconnecting…")}
          </span>
        </>
      ) : (
        <>
          <WifiSlashIcon className="size-4 text-destructive" />
          <span className="dark:font-extralight">
            {t(
              "Could not reconnect. Changes made now stay in this tab until the connection is restored.",
            )}
          </span>
          <Button size="sm" variant="outline" onClick={onRetry}>
            {t("Try again")}
          </Button>
        </>
      )}
    </div>
  );
};
