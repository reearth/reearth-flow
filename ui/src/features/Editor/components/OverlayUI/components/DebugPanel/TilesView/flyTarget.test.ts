import { describe, expect, test } from "vitest";

import { canFlyTo, flyTargetOf } from "./flyTarget";

const row = (crs: number[], geometry: unknown, has3D = true) => ({
  _values: { geometry, geometrySummary: { crs, has3D } },
});

const line = {
  type: "LineString",
  coordinates: [
    [139.7, 35.6, 50],
    [139.8, 35.7, 70],
  ],
};

const area = { west: 139.7, south: 35.6, east: 139.8, north: 35.7 };

// EPSG:6677 (JGD2011 zone IX), easting first as the table displays it, and
// where PROJ places it.
const zoneIxPoint = [34000, -12000];
const zoneIxLonLat = { lon: 140.209945737, lat: 35.891249687 };

const expectAt = (
  target: Awaited<ReturnType<typeof flyTargetOf>>,
  heights?: [number, number],
) => {
  expect(target).toBeDefined();
  expect(target?.west).toBeCloseTo(zoneIxLonLat.lon, 7);
  expect(target?.east).toBeCloseTo(zoneIxLonLat.lon, 7);
  expect(target?.south).toBeCloseTo(zoneIxLonLat.lat, 7);
  expect(target?.north).toBeCloseTo(zoneIxLonLat.lat, 7);
  expect(target?.minHeight).toBe(heights?.[0]);
  expect(target?.maxHeight).toBe(heights?.[1]);
};

describe("flyTargetOf", () => {
  test("lifts EPSG:6697 heights from the geoid to the ellipsoid, as the map draws them", async () => {
    expect(await flyTargetOf(row([6697], line))).toEqual({
      ...area,
      minHeight: 87,
      maxHeight: 107,
    });
  });

  test("keeps heights the map draws as they are", async () => {
    for (const crs of [4979, 6668]) {
      expect(await flyTargetOf(row([crs], line))).toEqual({
        ...area,
        minHeight: 50,
        maxHeight: 70,
      });
    }
  });

  test("keeps the heights of a row that mixes EPSG:6697 with another CRS", async () => {
    expect(await flyTargetOf(row([4979, 6697], line))).toEqual({
      ...area,
      minHeight: 50,
      maxHeight: 70,
    });
  });

  test("has no heights for a row without them", async () => {
    const flat = {
      type: "Polygon",
      coordinates: [
        [
          [139.7, 35.6],
          [139.8, 35.6],
          [139.8, 35.7],
          [139.7, 35.6],
        ],
      ],
    };
    const target = await flyTargetOf(row([6697], flat, false));
    expect(target).toEqual(area);
    expect(target?.minHeight).toBeUndefined();
    expect(target?.maxHeight).toBeUndefined();
  });

  test("lifts only the heights of a row's 3D parts, which are the ones it has", async () => {
    expect(
      await flyTargetOf(
        row([6697], {
          type: "GeometryCollection",
          geometries: [line, { type: "Point", coordinates: [139.75, 35.65] }],
        }),
      ),
    ).toEqual({ ...area, minHeight: 87, maxHeight: 107 });
  });

  test("converts a 2D row in a projected CRS to where the map draws it", async () => {
    expectAt(
      await flyTargetOf(
        row([6677], { type: "Point", coordinates: zoneIxPoint }, false),
      ),
    );
  });

  test("keeps the heights of a projected CRS without JGD2011 heights", async () => {
    expectAt(
      await flyTargetOf(
        row([6677], { type: "Point", coordinates: [...zoneIxPoint, 20] }),
      ),
      [20, 20],
    );
  });

  test("lifts the heights of a projected CRS with JGD2011 heights", async () => {
    expectAt(
      await flyTargetOf(
        row([10170], { type: "Point", coordinates: [...zoneIxPoint, 20] }),
      ),
      [57, 57],
    );
  });

  test("cannot place a row it cannot convert to longitude and latitude", async () => {
    const point = { type: "Point", coordinates: zoneIxPoint };
    // A CRS it does not convert, one projected CRS mixed with another, and none.
    for (const crs of [[30169], [6677, 6697], []]) {
      expect(await flyTargetOf(row(crs, point)), `${crs}`).toBeUndefined();
    }
  });
});

describe("canFlyTo", () => {
  test("agrees with whether flyTargetOf finds a target", async () => {
    const point = { type: "Point", coordinates: zoneIxPoint };
    const rows = [
      row([6697], line),
      row([6677], point, false),
      row([10170], point),
      row([30169], point),
      row([6677, 6697], point),
      row([], point),
      row([6697], {}),
      row([6677], { type: "Point", coordinates: [] }),
    ];
    for (const r of rows) {
      expect(canFlyTo(r), `${JSON.stringify(r)}`).toBe(
        (await flyTargetOf(r)) !== undefined,
      );
    }
  });
});
