/**
 * What rendered views draw beneath their data, and the credit each is owed.
 * Credits are kept here as data rather than taken from the services, so no
 * markup from elsewhere is ever put on the page.
 */

import type { ResolvedTheme } from "@flow/lib/theme";

/** One credit: `prefix`, then `label` linked to `url`, then `suffix`. */
export type Credit = {
  prefix?: string;
  label: string;
  url: string;
  suffix?: string;
};

const OPENSTREETMAP: Credit = {
  prefix: "© ",
  label: "OpenStreetMap",
  url: "https://www.openstreetmap.org/copyright",
  suffix: " contributors",
};

export type BasemapId = "map-light" | "map-dark" | "satellite";

/** One set of imagery tiles. */
export type Imagery = {
  /** A tile template. */
  url: string;
  /** The shallowest zoom fetched; the sets beneath show at shallower ones. */
  minZoom?: number;
  /** The deepest zoom the source has tiles for; deeper ones are stretched. */
  maxZoom: number;
};

export type Basemap = {
  id: BasemapId;
  /** Drawn in order, so each set covers the ones before it where it has tiles. */
  imagery: Imagery[];
  credits: Credit[];
};

const protomaps = (id: BasemapId, style: string): Basemap => ({
  id,
  imagery: [
    {
      url: `https://papers.reearth.land/styles/${style}/tile/{z}/{x}/{y}.webp`,
      maxZoom: 20,
    },
  ],
  credits: [
    {
      label: "Re:Earth Papers",
      url: "https://papers.reearth.land/attribution",
    },
    OPENSTREETMAP,
  ],
});

/** OpenStreetMap with building outlines, to check where features sit. */
export const MAP_LIGHT = protomaps("map-light", "protomaps-light");
export const MAP_DARK = protomaps("map-dark", "protomaps-dark");

/**
 * Sentinel-2 imagery of the whole world at 10 m, covered in Japan by GSI's
 * aerial photos from zoom 14. GSI has no tiles outside Japan at that zoom, and
 * none of its own below it, so Sentinel-2 shows there.
 */
export const SATELLITE: Basemap = {
  id: "satellite",
  imagery: [
    {
      url: "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/GoogleMapsCompatible/{z}/{y}/{x}.jpg",
      maxZoom: 14,
    },
    {
      url: "https://cyberjapandata.gsi.go.jp/xyz/seamlessphoto/{z}/{x}/{y}.jpg",
      minZoom: 14,
      maxZoom: 18,
    },
  ],
  credits: [
    // As EOX requires for the 2016 mosaic, which is under CC BY 4.0.
    {
      label: "EOxCloudless",
      url: "https://cloudless.eox.at",
      suffix:
        " by EOX IT Services GmbH (Contains modified Copernicus Sentinel data 2016 & 2017)",
    },
    {
      label: "CC BY 4.0",
      url: "https://creativecommons.org/licenses/by/4.0/",
    },
    // As GSI requires: its name or "地理院タイル", linked to its tile list.
    {
      label: "地理院タイル",
      url: "https://maps.gsi.go.jp/development/ichiran.html",
    },
  ],
};

/** Every basemap a view can show; kept the same, since changing it rebuilds the map. */
export const BASEMAPS: Basemap[] = [MAP_LIGHT, MAP_DARK, SATELLITE];

/** The map that suits a theme: the light one only for the light theme. */
export const mapFor = (theme: ResolvedTheme): Basemap =>
  theme === "light" ? MAP_LIGHT : MAP_DARK;

// Heights are above the ellipsoid, as the views' own heights are meant to be.
export const TERRAIN_URL =
  "https://terrain.reearth.land/cesium-mesh/ellipsoid/{z}/{x}/{y}.terrain";
export const TERRAIN_MAX_ZOOM = 14;

/** As the terrain service's own `layer.json` lists them. */
export const TERRAIN_CREDITS: Credit[] = [
  { label: "Re:Earth Terrain", url: "https://terrain.reearth.land/" },
  { label: "Mapterhorn", url: "https://mapterhorn.com/" },
  { label: "EGM2008 (NGA)", url: "https://earth-info.nga.mil/" },
  { label: "Protomaps", url: "https://protomaps.com/" },
  OPENSTREETMAP,
];
