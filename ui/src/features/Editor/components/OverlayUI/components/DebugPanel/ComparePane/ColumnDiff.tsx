import { memo } from "react";

import type { FeatureRowsStatus } from "@flow/lib/featureRows";
import { useLang, useT } from "@flow/lib/i18n";

import { diffColumns } from "./diffColumns";

type Props = {
  main: FeatureRowsStatus | null;
  compare: FeatureRowsStatus | null;
};

// How the compared port differs from the main one: both row counts, and the
// columns only one has. Shown once both loaded without error.
const ColumnDiff: React.FC<Props> = ({ main, compare }) => {
  const t = useT();
  const lang = useLang();

  if (main && compare && main.url === compare.url) {
    return (
      <span className="shrink-0 text-xs text-muted-foreground">
        {t("Same port as the main view")}
      </span>
    );
  }
  if (!main?.done || !compare?.done || main.error || compare.error) {
    return null;
  }

  const { added, removed } = diffColumns(main.columns, compare.columns);

  const format = (n: number) => n.toLocaleString(lang);

  return (
    <div className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground">
      <span>
        {t("Rows: {{compare}} here, {{main}} in main view", {
          compare: format(compare.totalRows),
          main: format(main.totalRows),
        })}
      </span>
      {/* Columns come from the loaded rows only, so a cut-off port can hide some. */}
      {(main.truncated || compare.truncated) && (
        <span>{t("Column diff covers loaded rows only")}</span>
      )}
      {added.length > 0 && (
        <span className="text-success" title={added.join("\n")}>
          {t("+{{count}} columns", { count: added.length })}
        </span>
      )}
      {removed.length > 0 && (
        <span className="text-destructive" title={removed.join("\n")}>
          {t("-{{count}} columns", { count: removed.length })}
        </span>
      )}
      {!added.length && !removed.length && <span>{t("Same columns")}</span>}
    </div>
  );
};

export default memo(ColumnDiff);
