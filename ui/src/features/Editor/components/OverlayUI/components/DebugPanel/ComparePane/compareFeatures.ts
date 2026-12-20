import type { GeometrySummary } from "@flow/lib/intermediateData";

/** A feature as the panel holds it once selected; see `toSelectedFeature`. */
export type ComparableFeature = {
  _values: {
    geometry?: unknown;
    attributes?: Record<string, unknown>;
    geometrySummary?: GeometrySummary;
  };
};

/** One attribute of the two features, and how it differs between them. */
export type AttributeDiff = {
  name: string;
  main: unknown;
  compare: unknown;
  status: "same" | "changed" | "onlyMain" | "onlyCompare";
};

export type FeatureDiff = {
  attributes: AttributeDiff[];
  differingAttributes: number;
  geometrySame: boolean;
  main: { geometryType: string; crs: string };
  compare: { geometryType: string; crs: string };
};

// Object keys are sorted first, so two values differing only in key order match.
const sortKeys = (value: unknown): unknown =>
  Array.isArray(value)
    ? value.map(sortKeys)
    : value && typeof value === "object"
      ? Object.fromEntries(
          Object.keys(value)
            .sort()
            .map((key) => [
              key,
              sortKeys((value as Record<string, unknown>)[key]),
            ]),
        )
      : value;

const fingerprint = (value: unknown) => {
  try {
    return JSON.stringify(sortKeys(value));
  } catch {
    return String(value);
  }
};

const geometryOf = (feature: ComparableFeature) => {
  const summary = feature._values.geometrySummary;
  return {
    geometryType: summary?.label ?? "",
    crs: summary?.crs.map((code) => `EPSG:${code}`).join(", ") ?? "",
  };
};

/**
 * How two features differ: each attribute either has, in the main feature's
 * order and then the compared one's, and whether their geometry is the same.
 */
export function compareFeatures(
  main: ComparableFeature,
  compare: ComparableFeature,
): FeatureDiff {
  const mainAttributes = main._values.attributes ?? {};
  const compareAttributes = compare._values.attributes ?? {};
  const names = [
    ...Object.keys(mainAttributes),
    ...Object.keys(compareAttributes).filter(
      (name) => !Object.hasOwn(mainAttributes, name),
    ),
  ];

  const attributes = names.map((name): AttributeDiff => {
    const inMain = Object.hasOwn(mainAttributes, name);
    const inCompare = Object.hasOwn(compareAttributes, name);
    const mainValue = mainAttributes[name];
    const compareValue = compareAttributes[name];
    const status = !inMain
      ? "onlyCompare"
      : !inCompare
        ? "onlyMain"
        : fingerprint(mainValue) === fingerprint(compareValue)
          ? "same"
          : "changed";
    return { name, main: mainValue, compare: compareValue, status };
  });

  return {
    attributes,
    differingAttributes: attributes.filter((a) => a.status !== "same").length,
    geometrySame:
      fingerprint(main._values.geometry ?? null) ===
      fingerprint(compare._values.geometry ?? null),
    main: geometryOf(main),
    compare: geometryOf(compare),
  };
}
