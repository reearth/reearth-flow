import type { FlyTarget } from "@flow/components/visualizations/TilesViewer";
import {
  geometryBounds,
  isConvertibleCrs,
  isGeographicCrs,
  toLonLatFrom,
} from "@flow/lib/intermediateData";
import type { GeometrySummary } from "@flow/lib/intermediateData";

/**
 * CRSs whose heights are JGD2011 (vertical) heights, above the geoid: EPSG:6697
 * and the Japan Plane Rectangular zones I-XIII that carry them.
 */
const hasJgd2011Heights = (epsg: number) =>
  epsg === 6697 || (epsg >= 10162 && epsg <= 10174);

/**
 * How far the geoid lies above the ellipsoid in Japan, in metres, for placing
 * JGD2011 heights where the map draws them. The true gap is 29–43 m on the
 * main islands, 37 m in Tokyo and about 49 m in Ogasawara.
 */
const GEOID_ABOVE_ELLIPSOID_JAPAN = 37;

/**
 * How a row's coordinates reach longitude and latitude: as they are, when
 * every CRS is geographic, or converted from its one projected CRS. Undefined
 * when they cannot, which includes a row mixing a projected CRS with another.
 */
const placementOf = (
  summary: GeometrySummary | undefined,
): { projected?: number } | undefined => {
  if (!summary?.crs.length) return;
  if (summary.crs.every(isGeographicCrs)) return {};
  const [only] = summary.crs;
  if (summary.crs.length === 1 && isConvertibleCrs(only)) {
    return { projected: only };
  }
  return;
};

/** Whether {@link flyTargetOf} finds somewhere on the map for a table row. */
export const canFlyTo = (row: any): boolean =>
  placementOf(row?._values?.geometrySummary) !== undefined &&
  geometryBounds(row._values.geometry) !== null;

/**
 * Where to fly to see a table row on the map, or undefined when its
 * coordinates cannot place it there. The area and heights are where the map
 * draws the row, which is in longitude, latitude and height above the
 * ellipsoid.
 */
export const flyTargetOf = async (row: any): Promise<FlyTarget | undefined> => {
  const summary: GeometrySummary | undefined = row?._values?.geometrySummary;
  const placement = placementOf(summary);
  if (!summary || !placement) return;
  const toLonLat =
    placement.projected === undefined
      ? undefined
      : await toLonLatFrom(placement.projected);
  const bounds = geometryBounds(row._values.geometry, toLonLat);
  if (!bounds) return;
  const { heights, ...area } = bounds;
  if (!heights) return area;
  // A row is lifted only when its one CRS has JGD2011 heights, since a row
  // that mixes CRSs does not say which heights are in which.
  const lift =
    summary.has3D &&
    summary.crs.length === 1 &&
    hasJgd2011Heights(summary.crs[0])
      ? GEOID_ABOVE_ELLIPSOID_JAPAN
      : 0;
  return {
    ...area,
    minHeight: heights.min + lift,
    maxHeight: heights.max + lift,
  };
};
