import { FrameCornersIcon, MapTrifoldIcon, XIcon } from "@phosphor-icons/react";
import type { ReactNode } from "react";
import {
  lazy,
  memo,
  Suspense,
  useEffect,
  useId,
  useMemo,
  useState,
} from "react";

import {
  IconButton,
  Label,
  RenderFallback,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@flow/components";
import {
  FEATURE_COLOR,
  SELECTED_COLOR,
} from "@flow/components/visualizations/featureColors";
import type {
  Heights,
  MapControls,
  TilesLayer,
} from "@flow/components/visualizations/TilesViewer";
import type { CameraLink } from "@flow/components/visualizations/TilesViewer/cameraLink";
import {
  BASEMAPS,
  mapFor,
  SATELLITE,
  TERRAIN_CREDITS,
} from "@flow/components/visualizations/TilesViewer/sources";
import type { IntermediateDataViewError } from "@flow/lib/gql/intermediateDataView";
import { useIntermediateDataView } from "@flow/lib/gql/intermediateDataView";
import { useLang, useT } from "@flow/lib/i18n";
import { useTheme } from "@flow/lib/theme";
import type {
  IntermediateDataView,
  IntermediateDataViewLayer,
  IntermediateDataViewRequest,
} from "@flow/types";

import Legend from "../Legend";
import { Notice, Rendering } from "../ViewStatus";

import MapCredits from "./MapCredits";

// The map engine is large, so it is fetched only when a map is first opened.
const loadTilesViewer = () =>
  import("@flow/components/visualizations/TilesViewer");
const TilesViewer = lazy(loadTilesViewer);

type Props = {
  request: IntermediateDataViewRequest;
  openError?: IntermediateDataViewError;
  selectedRow?: number;
  /** Shown over the map's corner, such as the selected row in brief. */
  overlay?: (map: MapState) => ReactNode;
  onPickRow: (row: number | null) => void;
  onRetry: () => void;
  onClose: () => void;
  /** Gets ways to move the map once it is ready, and loses them after. */
  onControls?: (controls: MapControls | undefined) => void;
  /** Moves this map together with the other maps on the link. */
  cameraLink?: CameraLink;
};

const isTilesLayer = (
  layer: IntermediateDataViewLayer,
): layer is TilesLayer & IntermediateDataViewLayer =>
  layer.format === "cesium3dTiles" || layer.format === "vectorTiles";

/** What the map is drawn on; which map depends on the theme. */
const GROUNDS = ["map", "satellite"] as const;
type Ground = (typeof GROUNDS)[number];
const isGround = (value: string | null): value is Ground =>
  GROUNDS.some((ground) => ground === value);

/** What an overlay may want to know of the map under it. */
export type MapState = {
  view: IntermediateDataView;
};

/** A whole port rendered as tiles, from asking for it to showing it. */
const TilesView: React.FC<Props> = ({
  request,
  openError,
  selectedRow,
  overlay,
  onPickRow,
  onRetry,
  onClose,
  onControls,
  cameraLink,
}) => {
  const t = useT();
  const terrainSwitchId = useId();
  // Kept here as well as passed on, for the header's fit-to-data button.
  const [controls, setControls] = useState<MapControls>();
  const handleControls = (next: MapControls | undefined) => {
    setControls(next);
    onControls?.(next);
  };
  const { resolvedTheme } = useTheme();
  const { useView, errorMessage } = useIntermediateDataView();
  const { view, error, isRendering, renderStartedAt } = useView(request);
  // Fetched while the render runs, so the map appears as soon as it is ready.
  // A failed fetch here is ignored; the map's own load fetches again and reports it.
  useEffect(() => {
    loadTilesViewer().catch(() => undefined);
  }, []);
  // Kept with the view, so the map is built again only for another view.
  const mapLayers = useMemo(
    () => view?.layers.filter(isTilesLayer) ?? [],
    [view],
  );
  const [terrain, setTerrain] = useState(false);
  const [ground, setGround] = useState<Ground>("map");
  // The map follows the theme, so it is never a bright patch on a dark page.
  const basemap = ground === "satellite" ? SATELLITE : mapFor(resolvedTheme);
  const groundLabels: Record<Ground, string> = {
    map: t("Map"),
    satellite: t("Satellite"),
  };
  // Kept with the view they came from, so another port's never show.
  // The view whose map could not be started, until the user tries again.
  const [failedViewId, setFailedViewId] = useState<string>();
  const [heightsOf, setHeightsOf] = useState<{
    viewId: string;
    heights: Heights;
  }>();

  const body = (() => {
    if (isRendering) {
      return (
        <Rendering
          message={t("Rendering the map…")}
          startedAt={renderStartedAt}
        />
      );
    }
    if (openError) {
      return <Notice message={errorMessage(openError)} onRetry={onRetry} />;
    }
    if (error) {
      const retryable =
        error.kind === "timedOut" ||
        error.kind === "renderLimitReached" ||
        error.kind === "unknown";
      return (
        <Notice
          message={errorMessage(error)}
          onRetry={retryable ? onRetry : undefined}
        />
      );
    }
    if (!view) return null;

    if (view.status === "ready" && failedViewId === view.id) {
      return (
        <Notice
          message={t("The map could not be displayed.")}
          onRetry={() => setFailedViewId(undefined)}
        />
      );
    }
    if (view.status === "ready" && mapLayers.length > 0) {
      return (
        <div className="flex h-full flex-col">
          <div className="relative min-h-0 flex-1">
            <RenderFallback
              message={t("The map could not be displayed.")}
              textSize="sm">
              <Suspense fallback={null}>
                <TilesViewer
                  layers={mapLayers}
                  basemaps={BASEMAPS}
                  basemap={basemap.id}
                  selectedRow={selectedRow}
                  terrain={terrain}
                  onPickRow={onPickRow}
                  onControls={handleControls}
                  cameraLink={cameraLink}
                  onError={() => setFailedViewId(view.id)}
                  onHeights={(heights) =>
                    setHeightsOf({ viewId: view.id, heights })
                  }
                />
              </Suspense>
            </RenderFallback>
            <Legend
              className="absolute top-2 left-2"
              entries={[
                { color: FEATURE_COLOR, label: t("Other features") },
                { color: SELECTED_COLOR, label: t("Selected feature") },
              ]}
            />
            {/* Shown in full again for each newly shown source. Kept clear
                of the overlay's row card, which is 16rem wide at the left. */}
            <MapCredits
              key={`${ground}-${terrain}`}
              className="absolute right-2 bottom-2 max-w-[calc(100%_-_17rem)]"
              credits={[
                ...basemap.credits,
                ...(terrain ? TERRAIN_CREDITS : []),
              ]}
            />
            {overlay?.({ view }) && (
              // Only the overlay itself takes clicks; the map around it
              // stays usable.
              <div className="pointer-events-none absolute inset-x-2 bottom-2 flex">
                {overlay({ view })}
              </div>
            )}
          </div>
          <div className="flex flex-wrap items-baseline gap-x-4 gap-y-0.5 px-2 py-1 text-xs text-muted-foreground">
            <Counts
              view={view}
              heights={
                heightsOf?.viewId === view.id ? heightsOf.heights : undefined
              }
            />
          </div>
        </div>
      );
    }
    if (view.status === "empty") {
      return (
        <Notice
          message={t("Nothing in this port can be drawn on a map.")}
          detail={view.error}
        />
      );
    }
    return (
      <Notice
        message={t("The map could not be rendered.")}
        detail={view.error}
        onRetry={view.status === "failed" ? onRetry : undefined}
      />
    );
  })();

  return (
    <div className="flex h-full flex-col rounded-md bg-card/60">
      <div className="flex items-center justify-between gap-2 border-b border-border p-2">
        <div className="flex items-center gap-2">
          <MapTrifoldIcon size={16} />
          <h3 className="text-sm">{t("Map")}</h3>
        </div>
        <div className="flex items-center gap-3">
          {view?.status === "ready" && (
            <Select
              value={ground}
              onValueChange={(value) => {
                if (isGround(value)) setGround(value);
              }}
              items={GROUNDS.map((value) => ({
                value,
                label: groundLabels[value],
              }))}>
              <SelectTrigger
                className="h-[26px] w-auto text-xs"
                aria-label={t("Basemap")}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {GROUNDS.map((value) => (
                  <SelectItem key={value} value={value}>
                    {groundLabels[value]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          {view?.status === "ready" && (
            <div className="flex items-center gap-2">
              <Label
                htmlFor={terrainSwitchId}
                className="text-xs font-light text-muted-foreground">
                {t("Terrain")}
              </Label>
              <Switch
                id={terrainSwitchId}
                checked={terrain}
                onCheckedChange={setTerrain}
              />
            </div>
          )}
          {view?.status === "ready" && controls && (
            <IconButton
              className="h-7 w-7"
              icon={<FrameCornersIcon size={16} />}
              onClick={controls.fitToData}
              tooltipText={t("Fit to data")}
            />
          )}
          <IconButton
            className="h-7 w-7"
            icon={<XIcon size={16} />}
            onClick={onClose}
            tooltipText={t("Close map")}
          />
        </div>
      </div>
      <div className="min-h-0 flex-1">{body}</div>
    </div>
  );
};

/**
 * How much of the port the map shows, and of each layer when it has both 3D
 * and 2D. Fewer drawn than selected is normal; features left out to keep tiles
 * small are a separate, stronger warning, since they stay missing at every
 * zoom.
 */
const Counts: React.FC<{ view: IntermediateDataView; heights?: Heights }> = ({
  view,
  heights,
}) => {
  const t = useT();
  const lang = useLang();
  const { selectedFeatures, renderedFeatures, sizeLimitedFeatures } = view;
  if (selectedFeatures === undefined || renderedFeatures === undefined) {
    return null;
  }
  return (
    <>
      <span>
        {t("{{rendered}} of {{selected}} features drawn", {
          rendered: renderedFeatures.toLocaleString(lang),
          selected: selectedFeatures.toLocaleString(lang),
        })}
      </span>
      {view.layers.length > 1 &&
        view.layers.map((layer) => {
          const counts = {
            rendered: layer.renderedFeatures.toLocaleString(lang),
            selected: layer.selectedFeatures.toLocaleString(lang),
          };
          return (
            <span key={layer.format}>
              {layer.format === "vectorTiles"
                ? t("2D: {{rendered}} of {{selected}}", counts)
                : t("3D: {{rendered}} of {{selected}}", counts)}
            </span>
          );
        })}
      {heights && (
        <span>
          {t("Heights {{min}} to {{max}} m", {
            min: heights.min.toLocaleString(lang, { maximumFractionDigits: 1 }),
            max: heights.max.toLocaleString(lang, { maximumFractionDigits: 1 }),
          })}
        </span>
      )}
      {!!sizeLimitedFeatures && (
        <span className="text-warning">
          {t(
            "{{features}} features are left out where tiles reached their size limit.",
            { features: sizeLimitedFeatures.toLocaleString(lang) },
          )}
        </span>
      )}
    </>
  );
};

export default memo(TilesView);
