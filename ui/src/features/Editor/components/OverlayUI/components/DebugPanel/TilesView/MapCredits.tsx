import { InfoIcon, XIcon } from "@phosphor-icons/react";
import { memo, useEffect, useRef, useState } from "react";

import type { Credit } from "@flow/components/visualizations/TilesViewer/sources";
import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";

/** How long the credits stay in full before folding away on their own. */
export const SHOWN_MS = 5000;

type Props = {
  credits: Credit[];
  className?: string;
};

const CreditLink: React.FC<{ credit: Credit }> = ({ credit }) => (
  <>
    {credit.prefix}
    <a
      href={credit.url}
      target="_blank"
      rel="noopener noreferrer"
      className="underline-offset-2 hover:underline">
      {credit.label}
    </a>
    {credit.suffix}
  </>
);

/**
 * Whom the map's ground is owed to, drawn over the map. The credits show in
 * full when they appear, then fold into a button after five seconds or the
 * first touch of the map; the button opens them in a box over the map's
 * centre. Remount it to show them in full again, as for newly shown sources.
 */
const MapCredits: React.FC<Props> = ({ credits, className }) => {
  const t = useT();
  const rootRef = useRef<HTMLDivElement>(null);
  const [expanded, setExpanded] = useState(true);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!expanded) return;
    const timer = setTimeout(() => setExpanded(false), SHOWN_MS);
    return () => clearTimeout(timer);
  }, [expanded]);

  // Touching the map, or anything over it but these credits, folds them and
  // closes the box.
  useEffect(() => {
    const area = rootRef.current?.parentElement;
    if (!area) return;
    const fold = (event: Event) => {
      if (rootRef.current?.contains(event.target as Node)) return;
      setExpanded(false);
      setOpen(false);
    };
    area.addEventListener("pointerdown", fold, true);
    area.addEventListener("wheel", fold, { capture: true, passive: true });
    return () => {
      area.removeEventListener("pointerdown", fold, true);
      area.removeEventListener("wheel", fold, true);
    };
  }, []);

  useEffect(() => {
    if (!open) return;
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [open]);

  if (credits.length === 0) return null;

  const box = "rounded bg-card/90 px-2 py-1 text-xs text-muted-foreground";

  return (
    <div ref={rootRef} className="contents">
      {expanded ? (
        <p className={cn("text-right", box, className)}>
          {credits.map((credit, index) => (
            <span key={credit.url + credit.label}>
              {index > 0 && " · "}
              <CreditLink credit={credit} />
            </span>
          ))}
        </p>
      ) : (
        <button
          type="button"
          className={cn(
            "flex items-center hover:text-foreground",
            box,
            className,
          )}
          aria-label={t("Map credits")}
          aria-expanded={open}
          onClick={() => setOpen((wasOpen) => !wasOpen)}>
          <InfoIcon size={14} />
        </button>
      )}
      {open && (
        // Only the box takes clicks; the map around it stays usable.
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-4">
          <div
            role="dialog"
            aria-label={t("Map credits")}
            className="pointer-events-auto flex max-w-sm flex-col gap-2 rounded-md border border-border bg-card p-3 text-xs text-muted-foreground shadow-md">
            <div className="flex items-center justify-between gap-4">
              <span className="font-medium text-foreground">
                {t("Map credits")}
              </span>
              <button
                type="button"
                className="hover:text-foreground"
                aria-label={t("Close")}
                onClick={() => setOpen(false)}>
                <XIcon size={14} />
              </button>
            </div>
            <ul className="flex flex-col gap-1">
              {credits.map((credit) => (
                <li key={credit.url + credit.label}>
                  <CreditLink credit={credit} />
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
    </div>
  );
};

export default memo(MapCredits);
