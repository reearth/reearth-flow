import { BracketsCurlyIcon, RowsIcon } from "@phosphor-icons/react";
import { useRef } from "react";

import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";

export type ParamsView = "form" | "json";

type Props = {
  value: ParamsView;
  onChange: (view: ParamsView) => void;
};

/**
 * Two-way switch between the params form and its raw JSON. It is one tab stop,
 * and the arrow keys move the choice, as in a radio group.
 */
const ParamsViewSwitch: React.FC<Props> = ({ value, onChange }) => {
  const t = useT();
  const buttonsRef = useRef<(HTMLButtonElement | null)[]>([]);
  const options: { view: ParamsView; label: string; icon: React.ReactNode }[] =
    [
      { view: "form", label: t("Form"), icon: <RowsIcon /> },
      { view: "json", label: t("JSON"), icon: <BracketsCurlyIcon /> },
    ];

  return (
    <div
      role="radiogroup"
      aria-label={t("Parameters view")}
      className="inline-flex shrink-0 rounded-md border border-primary/50 bg-secondary p-0.5">
      {options.map(({ view, label, icon }, index) => {
        const selected = value === view;
        return (
          <button
            key={view}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={selected ? 0 : -1}
            ref={(element) => {
              buttonsRef.current[index] = element;
            }}
            onKeyDown={(event) => {
              const step =
                event.key === "ArrowRight" || event.key === "ArrowDown"
                  ? 1
                  : event.key === "ArrowLeft" || event.key === "ArrowUp"
                    ? -1
                    : 0;
              if (step === 0) return;
              event.preventDefault();
              const next = (index + step + options.length) % options.length;
              buttonsRef.current[next]?.focus();
              onChange(options[next].view);
            }}
            // Keeps focus here when the view it replaces held it; Safari does
            // not focus a clicked button by itself.
            onClick={(event) => {
              event.currentTarget.focus();
              onChange(view);
            }}
            className={cn(
              "flex h-6 items-center gap-1 rounded-sm px-2 text-xs transition-colors",
              selected
                ? "bg-accent text-foreground dark:bg-primary"
                : "text-muted-foreground hover:bg-primary/50 hover:text-foreground",
            )}>
            {icon}
            {label}
          </button>
        );
      })}
    </div>
  );
};

export default ParamsViewSwitch;
