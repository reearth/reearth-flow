import { BracketsCurlyIcon, RowsIcon } from "@phosphor-icons/react";

import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";

export type ParamsView = "form" | "json";

type Props = {
  value: ParamsView;
  onChange: (view: ParamsView) => void;
};

/** Two-way switch between the params form and its raw JSON. */
const ParamsViewSwitch: React.FC<Props> = ({ value, onChange }) => {
  const t = useT();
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
      {options.map(({ view, label, icon }) => {
        const selected = value === view;
        return (
          <button
            key={view}
            type="button"
            role="radio"
            aria-checked={selected}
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
