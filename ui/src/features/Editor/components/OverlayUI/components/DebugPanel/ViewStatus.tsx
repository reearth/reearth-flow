import { useEffect, useState } from "react";

import { Button, LoadingDots } from "@flow/components";
import { useLang, useT } from "@flow/lib/i18n";

/** How long a render runs before the elapsed time and the duration hint appear. */
export const SHOW_ELAPSED_AFTER_MS = 5_000;

/** A render in progress, and how long it has been going once it is no longer quick. */
export const Rendering: React.FC<{ message: string; startedAt?: number }> = ({
  message,
  startedAt,
}) => {
  const t = useT();
  const [mountedAt] = useState(() => Date.now());
  const [now, setNow] = useState(mountedAt);

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);

  const elapsed = now - (startedAt ?? mountedAt);
  const isSlow = elapsed >= SHOW_ELAPSED_AFTER_MS;

  // The equal outer rows keep the animation centered. The message sits under it; the time and hint sit at the bottom.
  return (
    <div className="grid h-full grid-rows-[1fr_auto_1fr] justify-items-center px-4 text-center text-muted-foreground">
      <div className="row-start-2">
        <LoadingDots />
      </div>
      <div className="row-start-3 flex flex-col items-center justify-between pt-4 pb-4">
        <p className="text-sm">{message}</p>
        {isSlow && (
          <div className="flex flex-col items-center gap-1">
            {startedAt !== undefined && (
              <p className="text-sm">
                <Elapsed ms={elapsed} />
              </p>
            )}
            <p className="text-xs">
              {t(
                "This usually takes a few seconds, and can take up to two minutes.",
              )}
            </p>
          </div>
        )}
      </div>
    </div>
  );
};

/** A duration as minutes and seconds. */
const Elapsed: React.FC<{ ms: number }> = ({ ms }) => {
  const lang = useLang();
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const minutes = Math.floor(seconds / 60);
  const rest = (seconds % 60).toLocaleString(lang, { minimumIntegerDigits: 2 });
  return (
    <span className="tabular-nums">
      {minutes.toLocaleString(lang)}:{rest}
    </span>
  );
};

/** Why there is nothing to show, and a way to ask again where that can help. */
export const Notice: React.FC<{
  message: string;
  detail?: string;
  onRetry?: () => void;
}> = ({ message, detail, onRetry }) => {
  const t = useT();
  return (
    <div className="flex h-full flex-col items-center justify-center gap-2 p-4 text-center">
      <p className="text-sm">{message}</p>
      {detail && <p className="text-xs text-muted-foreground">{detail}</p>}
      {onRetry && (
        <Button variant="outline" size="sm" onClick={onRetry}>
          {t("Try again")}
        </Button>
      )}
    </div>
  );
};
