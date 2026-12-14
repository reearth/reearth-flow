import { describe, expect, test } from "vitest";

import { isConvertibleCrs, toLonLatFrom } from "./projected";

// Expected values come from PROJ (`cs2cs EPSG:<code> EPSG:4326`), which is
// what the renderer converts with. Positions are as the table displays them:
// easting first.
const expectPlaced = async (
  epsg: number,
  [x, y]: [number, number],
  [lon, lat]: [number, number],
) => {
  const toLonLat = await toLonLatFrom(epsg);
  expect(toLonLat, `EPSG:${epsg}`).toBeDefined();
  const [gotLon, gotLat] = toLonLat?.(x, y) ?? [NaN, NaN];
  expect(gotLon, `EPSG:${epsg} longitude`).toBeCloseTo(lon, 7);
  expect(gotLat, `EPSG:${epsg} latitude`).toBeCloseTo(lat, 7);
};

describe("toLonLatFrom", () => {
  test("places every JGD2011 Plane Rectangular zone as PROJ does", async () => {
    const zones: [number, number, number][] = [
      [6669, 129.5214054, 33.00901583],
      [6670, 131.0214054, 33.00901583],
      [6671, 132.188853288, 36.00901118],
      [6672, 133.5214054, 33.00901583],
      [6673, 134.355519955, 36.00901118],
      [6674, 136.022186621, 36.00901118],
      [6675, 137.188853288, 36.00901118],
      [6676, 138.522186621, 36.00901118],
      [6677, 139.855519955, 36.00901118],
      [6678, 140.856759641, 40.009004725],
      [6679, 140.274941994, 44.008998079],
      [6680, 142.274941994, 44.008998079],
      [6681, 144.274941994, 44.008998079],
      [6682, 142.019980009, 26.009025766],
      [6683, 127.519980009, 26.009025766],
      [6684, 124.019980009, 26.009025766],
      [6685, 131.019980009, 26.009025766],
      [6686, 136.019114857, 20.009032941],
      [6687, 154.019980009, 26.009025766],
    ];
    for (const [epsg, lon, lat] of zones) {
      await expectPlaced(epsg, [2000, 1000], [lon, lat]);
    }
  });

  test("places the other Japanese, UTM and web map CRSs as PROJ does", async () => {
    const tokyo: [number, number] = [140.209945737, 35.891249687];
    // JGD2000 zone IX, and JGD2011 zone IX with JGD2011 heights.
    await expectPlaced(2451, [34000, -12000], tokyo);
    await expectPlaced(10170, [34000, -12000], tokyo);
    // JGD2011 and JGD2000 UTM zone 53N.
    await expectPlaced(6690, [500000, 3950000], [135, 35.693914823]);
    await expectPlaced(3099, [500000, 3950000], [135, 35.693914823]);
    await expectPlaced(32654, [388000, 3950000], [139.762212997, 35.687550903]);
    await expectPlaced(32754, [500000, 6250000], [141, -33.890365229]);
    await expectPlaced(
      3857,
      [15558000, 4257000],
      [139.759891903, 35.682344227],
    );
  });

  test("converts only the CRSs it knows", async () => {
    // Tokyo datum zones need a datum shift this does not make.
    for (const epsg of [30169, 2154, 4326, 6697, 10175]) {
      expect(isConvertibleCrs(epsg), `EPSG:${epsg}`).toBe(false);
      expect(await toLonLatFrom(epsg)).toBeUndefined();
    }
  });
});
