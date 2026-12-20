import { describe, expect, it } from "vitest";

import { compareFeatures } from "./compareFeatures";
import type { ComparableFeature } from "./compareFeatures";

const feature = (
  attributes: Record<string, unknown>,
  geometry: unknown = { Point: [139.7, 35.6] },
): ComparableFeature => ({
  _values: {
    attributes,
    geometry,
    geometrySummary: {
      label: "Point (2D)",
      has2D: true,
      has3D: false,
      crs: [4326],
      hasPartWithoutCrs: false,
      has3DWithCrs: false,
      has3DSurface: false,
      has3DNonSurface: false,
    },
  },
});

describe("compareFeatures", () => {
  it("marks each attribute as same, changed, or only on one side", () => {
    const diff = compareFeatures(
      feature({ id: "a", height: 10, old: true }),
      feature({ id: "a", height: 12, added: "x" }),
    );

    expect(diff.attributes).toEqual([
      { name: "id", main: "a", compare: "a", status: "same" },
      { name: "height", main: 10, compare: 12, status: "changed" },
      { name: "old", main: true, compare: undefined, status: "onlyMain" },
      { name: "added", main: undefined, compare: "x", status: "onlyCompare" },
    ]);
    expect(diff.differingAttributes).toBe(3);
  });

  it("compares structured values by content", () => {
    const diff = compareFeatures(
      feature({ tags: { a: [1, 2] } }),
      feature({ tags: { a: [1, 2] } }),
    );
    expect(diff.attributes[0].status).toBe("same");
    expect(diff.differingAttributes).toBe(0);
  });

  it("treats values differing only in key order as the same", () => {
    const diff = compareFeatures(
      feature({ tags: { a: 1, b: { c: 2, d: 3 } } }),
      feature({ tags: { b: { d: 3, c: 2 }, a: 1 } }),
    );
    expect(diff.attributes[0].status).toBe("same");
  });

  it("tells whether the geometry is the same, with each side's type and CRS", () => {
    const same = compareFeatures(feature({}), feature({}));
    expect(same.geometrySame).toBe(true);
    expect(same.main).toEqual({ geometryType: "Point (2D)", crs: "EPSG:4326" });

    const moved = compareFeatures(
      feature({}),
      feature({}, { Point: [139.8, 35.6] }),
    );
    expect(moved.geometrySame).toBe(false);
  });
});
