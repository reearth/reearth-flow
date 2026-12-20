import type { ReactNode } from "react";
import { memo, useId, useMemo } from "react";

import { Label, Switch } from "@flow/components";
import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";
import { safeSerialize } from "@flow/utils/valueSummary";

import { compareFeatures } from "./compareFeatures";
import type { AttributeDiff, ComparableFeature } from "./compareFeatures";

type Props = {
  main: ComparableFeature;
  compare: ComparableFeature;
  mainLabel: string;
  compareLabel: string;
  onlyDifferences: boolean;
  onOnlyDifferencesChange: (only: boolean) => void;
  /** Things the user can do with the pair, shown in the header. */
  actions?: ReactNode;
};

const ROW_STYLE: Record<AttributeDiff["status"], string> = {
  same: "",
  changed: "bg-warning/10",
  onlyMain: "bg-destructive/10",
  onlyCompare: "bg-success/10",
};

/**
 * Two features side by side: their geometry in brief and every attribute
 * either has, with the ones that differ marked.
 */
const FeatureCompare: React.FC<Props> = ({
  main,
  compare,
  mainLabel,
  compareLabel,
  onlyDifferences,
  onOnlyDifferencesChange,
  actions,
}) => {
  const t = useT();
  const onlyDiffId = useId();
  const diff = useMemo(() => compareFeatures(main, compare), [main, compare]);

  const shown = onlyDifferences
    ? diff.attributes.filter((a) => a.status !== "same")
    : diff.attributes;

  const cell = (present: boolean, value: unknown) =>
    present ? (
      <span className="break-all">{safeSerialize(value)}</span>
    ) : (
      <span className="text-muted-foreground italic">{t("absent")}</span>
    );

  return (
    <div className="flex h-full flex-col gap-2 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-3">
          <span>
            {t("{{count}} of {{total}} attributes differ", {
              count: diff.differingAttributes,
              total: diff.attributes.length,
            })}
          </span>
          <span
            className={
              diff.geometrySame ? "text-muted-foreground" : "text-warning"
            }>
            {diff.geometrySame
              ? t("Geometry is the same")
              : t("Geometry differs")}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1">
            <Label
              htmlFor={onlyDiffId}
              className="text-xs font-light text-muted-foreground">
              {t("Only differences")}
            </Label>
            <Switch
              id={onlyDiffId}
              checked={onlyDifferences}
              onCheckedChange={onOnlyDifferencesChange}
            />
          </div>
          {actions}
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-auto rounded border">
        <table className="w-full table-fixed border-collapse">
          <thead className="sticky top-0 bg-card">
            <tr className="text-left">
              <th className="w-1/4 border-b p-1 font-medium">
                {t("Attribute")}
              </th>
              <th className="truncate border-b p-1 font-medium">{mainLabel}</th>
              <th className="truncate border-b p-1 font-medium">
                {compareLabel}
              </th>
            </tr>
          </thead>
          <tbody>
            <tr
              className={cn(
                diff.main.geometryType !== diff.compare.geometryType &&
                  ROW_STYLE.changed,
              )}>
              <td className="border-b p-1 text-muted-foreground">
                {t("Geometry type")}
              </td>
              <td className="border-b p-1">{diff.main.geometryType || "-"}</td>
              <td className="border-b p-1">
                {diff.compare.geometryType || "-"}
              </td>
            </tr>
            <tr
              className={cn(
                diff.main.crs !== diff.compare.crs && ROW_STYLE.changed,
              )}>
              <td className="border-b p-1 text-muted-foreground">{t("CRS")}</td>
              <td className="border-b p-1">{diff.main.crs || "-"}</td>
              <td className="border-b p-1">{diff.compare.crs || "-"}</td>
            </tr>
            {shown.map((attribute) => (
              <tr key={attribute.name} className={ROW_STYLE[attribute.status]}>
                <td className="border-b p-1 align-top break-all">
                  {attribute.name}
                </td>
                <td className="border-b p-1 align-top">
                  {cell(attribute.status !== "onlyCompare", attribute.main)}
                </td>
                <td className="border-b p-1 align-top">
                  {cell(attribute.status !== "onlyMain", attribute.compare)}
                </td>
              </tr>
            ))}
            {shown.length === 0 && (
              <tr>
                <td
                  colSpan={3}
                  className="p-2 text-center text-muted-foreground">
                  {t("Every attribute is the same")}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};

export default memo(FeatureCompare);
