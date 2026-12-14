/**
 * Projected CRSs whose coordinates the browser can place on the globe, by
 * converting them to longitude and latitude with proj4. Only CRSs listed here
 * can be converted; proj4 is loaded the first time one is.
 */

/** Longitude and latitude in degrees, from a displayed position's first two coordinates. */
export type ToLonLat = (x: number, y: number) => [number, number];

/** The origin (latitude, longitude) of each Japan Plane Rectangular zone, I to XIX. */
const PLANE_RECTANGULAR_ORIGINS: [number, number][] = [
  [33, 129.5],
  [33, 131],
  [36, 132 + 1 / 6],
  [33, 133.5],
  [36, 134 + 1 / 3],
  [36, 136],
  [36, 137 + 1 / 6],
  [36, 138.5],
  [36, 139 + 5 / 6],
  [40, 140 + 5 / 6],
  [44, 140.25],
  [44, 142.25],
  [44, 144.25],
  [26, 142],
  [26, 127.5],
  [26, 124],
  [26, 131],
  [20, 136],
  [26, 154],
];

const GRS80 = "+ellps=GRS80 +towgs84=0,0,0,0,0,0,0 +units=m +no_defs";

const planeRectangular = (zone: number) => {
  const [lat, lon] = PLANE_RECTANGULAR_ORIGINS[zone];
  return `+proj=tmerc +lat_0=${lat} +lon_0=${lon} +k=0.9999 +x_0=0 +y_0=0 ${GRS80}`;
};

/** The first EPSG code of a run of zones, and how many zones the run has. */
const inRun = (epsg: number, first: number, count: number) =>
  epsg >= first && epsg < first + count ? epsg - first : undefined;

/**
 * The proj4 definition of a projected CRS's horizontal axes, or undefined
 * when it is not one the browser converts. Each definition is PROJ's own for
 * that code.
 */
export const projectedDefinition = (epsg: number): string | undefined => {
  // JGD2000 and JGD2011 zones, and JGD2011 zones I-XIII with JGD2011 heights.
  const zone =
    inRun(epsg, 2443, 19) ?? inRun(epsg, 6669, 19) ?? inRun(epsg, 10162, 13);
  if (zone !== undefined) return planeRectangular(zone);
  // JGD2011 and JGD2000 UTM zones 51N-55N.
  const jgdUtm = inRun(epsg, 6688, 5) ?? inRun(epsg, 3097, 5);
  if (jgdUtm !== undefined) return `+proj=utm +zone=${51 + jgdUtm} ${GRS80}`;
  const north = inRun(epsg, 32601, 60);
  if (north !== undefined) {
    return `+proj=utm +zone=${north + 1} +datum=WGS84 +units=m +no_defs`;
  }
  const south = inRun(epsg, 32701, 60);
  if (south !== undefined) {
    return `+proj=utm +zone=${south + 1} +south +datum=WGS84 +units=m +no_defs`;
  }
  if (epsg === 3857) {
    return "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 +units=m +nadgrids=@null +no_defs";
  }
  return undefined;
};

export const isConvertibleCrs = (epsg: number) =>
  projectedDefinition(epsg) !== undefined;

/** Converts a projected CRS's displayed (easting, northing) to longitude and latitude. */
export const toLonLatFrom = async (
  epsg: number,
): Promise<ToLonLat | undefined> => {
  const definition = projectedDefinition(epsg);
  if (!definition) return undefined;
  const { default: proj4 } = await import("proj4");
  const converter = proj4(definition, "WGS84");
  return (x, y) => {
    const [lon, lat] = converter.forward([x, y]);
    return [lon, lat];
  };
};
