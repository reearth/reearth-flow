import { CubeIcon, MapTrifoldIcon, XIcon } from "@phosphor-icons/react";
import {
  memo,
  useCallback,
  useEffect,
  useEffectEvent,
  useId,
  useState,
} from "react";

import {
  Button,
  IconButton,
  Label,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@flow/components";
import BasicBoiler from "@flow/components/BasicBoiler";
import { createOrbitLink } from "@flow/components/visualizations/GlbViewer/orbitLink";
import type { MapControls } from "@flow/components/visualizations/TilesViewer";
import type { CameraLink } from "@flow/components/visualizations/TilesViewer/cameraLink";
import {
  compareRowsClient,
  matchKeyOf,
  useFeatureRows,
} from "@flow/lib/featureRows";
import type { FeatureRowsStatus, FeatureTableRow } from "@flow/lib/featureRows";
import {
  IntermediateDataViewError,
  useIntermediateDataView,
  useRendersInFlight,
} from "@flow/lib/gql/intermediateDataView";
import { useT } from "@flow/lib/i18n";

import { toSelectedFeature } from "../hooks";
import ModelView from "../ModelView";
import TableViewer from "../TableViewer";
import FeatureDetails from "../TableViewer/FeatureDetails";
import TilesView from "../TilesView";
import { canFlyTo, flyTargetOf } from "../TilesView/flyTarget";
import RowCard from "../TilesView/RowCard";
import UnloadedRowCard from "../TilesView/UnloadedRowCard";

import ColumnDiff from "./ColumnDiff";
import FeatureCompare from "./FeatureCompare";

// The match option for a feature's own id, kept apart from attribute names.
const FEATURE_ID = "\u0000featureId";

type Props = {
  debugJobId: string;
  dataURLs: { key: string; name: string; fileId?: string }[];
  // The port the main pane shows, which the compare pane opens away from and
  // diffs its columns against.
  mainURL: string;
  mainStatus: FeatureRowsStatus | null;
  // The feature selected in the main pane, which this pane finds its match for.
  mainFeature: any;
  // Whether the main pane's map is open, which is when linking maps applies.
  mainMapOpen: boolean;
  cameraLink: CameraLink;
  mapsLinked: boolean;
  onMapsLinkedChange: (linked: boolean) => void;
  onClose: () => void;
};

// A second, independent view of one of the selected ports, shown beside the
// main table so two ports can be read side by side.
const ComparePane: React.FC<Props> = ({
  debugJobId,
  dataURLs,
  mainURL,
  mainStatus,
  mainFeature,
  mainMapOpen,
  cameraLink,
  mapsLinked,
  onMapsLinkedChange,
  onClose,
}) => {
  const t = useT();
  const linkSwitchId = useId();
  const client = compareRowsClient();

  const firstOtherPort = () =>
    (dataURLs.find((d) => d.key !== mainURL) ?? dataURLs[0])?.key ?? "";
  // Fixed when the pane opens, so moving the main pane never moves this one.
  const [pickedURL, setPickedURL] = useState(firstOtherPort);
  const url = dataURLs.some((d) => d.key === pickedURL)
    ? pickedURL
    : firstOtherPort();

  // Closing the pane or changing run ends the worker, freeing its memory.
  useEffect(() => () => client.clear(), [client, debugJobId]);

  const rows = useFeatureRows(url, client);
  const { readLine } = rows;
  const loadedRowCount = rows.status?.rowCount ?? 0;
  const session = rows.status?.session ?? 0;

  // The main feature a selection here was made against. A selection is
  // compared with the main one only while that is still the main selection.
  const mainKey = mainFeature ? `${mainURL}\u0000${mainFeature._row}` : null;
  const [selection, setSelection] = useState<{
    url: string;
    row: number;
    pairedWith: string | null;
  } | null>(null);
  const selectedRow = selection?.url === url ? selection.row : null;
  // Whether the last feature picked on the map is one the table has not loaded.
  const [pickedUnloadedRow, setPickedUnloadedRow] = useState(false);

  const { requestView } = useIntermediateDataView();

  const [loadedFeature, setLoadedFeature] = useState<{
    url: string;
    session: number;
    row: number;
    feature: any;
  } | null>(null);

  const selectedRowLoaded =
    selectedRow !== null && selectedRow < loadedRowCount;

  useEffect(() => {
    if (selectedRow === null || !selectedRowLoaded) return;
    let cancelled = false;
    void readLine(selectedRow).then((text) => {
      if (cancelled || text === null) return;
      const feature = toSelectedFeature(text, selectedRow);
      if (feature)
        setLoadedFeature({ url, session, row: selectedRow, feature });
    });
    return () => {
      cancelled = true;
    };
  }, [url, readLine, selectedRow, selectedRowLoaded, session]);

  const selectedFeature =
    selectedRow !== null &&
    loadedFeature?.url === url &&
    loadedFeature.session === session &&
    loadedFeature.row === selectedRow
      ? loadedFeature.feature
      : null;

  // Clicking the selected row again clears the selection.
  const handleRowSingleClick = useCallback(
    (row: FeatureTableRow) => {
      setPickedUnloadedRow(false);
      setSelection(
        row._row === selectedRow
          ? null
          : { url, row: row._row, pairedWith: mainKey },
      );
    },
    [mainKey, selectedRow, url],
  );

  const handleRowDoubleClick = useCallback(
    (row: FeatureTableRow) =>
      setSelection({ url, row: row._row, pairedWith: mainKey }),
    [mainKey, url],
  );

  // Follow mode: selecting a feature in the main pane selects its match here,
  // by feature id within a run, or by an attribute such as gml_id.
  const [follow, setFollow] = useState(true);
  const followSwitchId = useId();
  const [matchBy, setMatchBy] = useState(FEATURE_ID);
  const sharedColumns = (mainStatus?.columns ?? []).filter((column) =>
    rows.status?.columns.includes(column),
  );
  // An attribute is kept as chosen even before both ports show it, so the
  // match never quietly switches to another key.
  const matchKey = matchBy === FEATURE_ID ? null : matchBy;
  const matchOptions =
    matchKey === null || sharedColumns.includes(matchKey)
      ? sharedColumns
      : [...sharedColumns, matchKey];
  const matchValue = mainFeature
    ? matchKeyOf(
        matchKey === null
          ? mainFeature._featureId
          : mainFeature._values?.attributes?.[matchKey],
      )
    : null;
  const { find } = rows;
  const compareDone = !!rows.status?.done;
  const lookup = `${url}\u0000${matchKey}\u0000${matchValue}\u0000${mainKey}`;
  const [match, setMatch] = useState<{
    lookup: string;
    row: number;
    done: boolean;
  }>();
  // A miss while the port was loading is asked again once it has loaded, as
  // the match may be in the rows that came later.
  const retryOnLoad =
    match?.lookup === lookup && match.row < 0 && !match.done && compareDone;

  const runLookup = useEffectEvent(() => {
    if (!follow || matchValue === null) return;
    let cancelled = false;
    const done = compareDone;
    void find(matchKey, matchValue).then((row) => {
      if (cancelled) return;
      setMatch({ lookup, row, done });
      setSelection(row >= 0 ? { url, row, pairedWith: mainKey } : null);
    });
    return () => {
      cancelled = true;
    };
  });
  // Asked again only for a new lookup or a retry, so a row the user picked
  // here meanwhile stays selected.
  useEffect(() => runLookup(), [follow, lookup, retryOnLoad]);

  const followPending =
    follow && !!mainFeature && matchValue !== null && match?.lookup !== lookup;
  const missed = match?.lookup === lookup && match.row < 0;
  const noMatchMessage =
    !follow || !mainFeature || followPending
      ? null
      : matchValue === null
        ? t("The main feature has nothing to match by")
        : !missed
          ? null
          : !compareDone
            ? t("Not found in the rows loaded so far")
            : rows.status?.truncated
              ? t("Not found in the loaded rows")
              : t("No matching feature in this port");

  const mainLabel = dataURLs.find((d) => d.key === mainURL)?.name ?? "";
  const compareLabel = dataURLs.find((d) => d.key === url)?.name ?? "";

  // Both features as 3D models, orbiting together. Shown while the pair it
  // was opened for is still the selected pair.
  const fileIdOf = (key: string) => dataURLs.find((d) => d.key === key)?.fileId;
  const mainFileId = fileIdOf(mainURL);
  const [orbitLink] = useState(createOrbitLink);
  const [models, setModels] = useState<{
    mainFileId: string;
    mainRow: number;
    fileId: string;
    row: number;
  }>();
  const [modelErrors, setModelErrors] = useState<{
    main?: IntermediateDataViewError;
    compare?: IntermediateDataViewError;
  }>({});
  const modelsShown =
    !!models &&
    models.mainFileId === mainFileId &&
    models.mainRow === mainFeature?._row &&
    models.fileId === fileIdOf(url) &&
    models.row === selectedRow;
  // Both renders start at once, so both of the allowed render slots must be free.
  const rendersInFlight = useRendersInFlight();
  const canOpenBothIn3D =
    !!mainFileId &&
    !!fileIdOf(url) &&
    !!mainFeature?._values?.geometrySummary?.has3DWithCrs &&
    !!selectedFeature?._values?.geometrySummary?.has3DWithCrs;

  const requestModel = useCallback(
    (side: "main" | "compare", fileId: string, row: number) => {
      setModelErrors((errors) => ({ ...errors, [side]: undefined }));
      requestView({ jobId: debugJobId, fileId, row }).catch((err: unknown) => {
        if (
          err instanceof IntermediateDataViewError &&
          err.kind === "tooManyRenders"
        ) {
          setModelErrors((errors) => ({ ...errors, [side]: err }));
        }
      });
    },
    [debugJobId, requestView],
  );

  const handleOpenBothIn3D = () => {
    const fileId = fileIdOf(url);
    if (!mainFileId || !fileId || !mainFeature || selectedRow === null) return;
    setModels({
      mainFileId,
      mainRow: mainFeature._row,
      fileId,
      row: selectedRow,
    });
    requestModel("main", mainFileId, mainFeature._row);
    requestModel("compare", fileId, selectedRow);
  };

  // The port's map, open for the port it was asked of, as in the main pane.
  const fileId = dataURLs.find((d) => d.key === url)?.fileId;
  const [mapFileId, setMapFileId] = useState<string>();
  const [mapOpenError, setMapOpenError] = useState<IntermediateDataViewError>();
  const mapRequest =
    mapFileId && mapFileId === fileId
      ? { jobId: debugJobId, fileId: mapFileId }
      : undefined;

  const handleShowOnMap = () => {
    if (!fileId) return;
    setMapFileId(fileId);
    setMapOpenError(undefined);
    requestView({ jobId: debugJobId, fileId }).catch((err: unknown) => {
      if (
        err instanceof IntermediateDataViewError &&
        err.kind === "tooManyRenders"
      ) {
        setMapOpenError(err);
      }
    });
  };

  const [mapControls, setMapControls] = useState<MapControls>();
  // With the map open, the selected row's details replace it until going back.
  const [detailsOverMap, setDetailsOverMap] = useState(false);

  const handlePickRow = (row: number | null) => {
    const loaded = row !== null && row < loadedRowCount;
    setPickedUnloadedRow(row !== null && !loaded);
    setDetailsOverMap(false);
    setSelection(loaded ? { url, row, pairedWith: mainKey } : null);
  };

  const zoomToSelected = useCallback(() => {
    flyTargetOf(selectedFeature)
      .then((target) => target && mapControls?.flyTo(target))
      .catch((error) =>
        console.warn("Failed to place the row on the map:", error),
      );
  }, [mapControls, selectedFeature]);

  const comparing =
    !!mainFeature && !!selectedFeature && selection?.pairedWith === mainKey;
  const showDetails =
    (selectedRow !== null || modelsShown || followPending) &&
    (!mapRequest || detailsOverMap);
  const [onlyDifferences, setOnlyDifferences] = useState(true);

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2 py-2">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <Select
            value={url}
            onValueChange={(v) => v != null && setPickedURL(v)}
            items={dataURLs.map(({ key, name }) => ({
              value: key,
              label: name,
            }))}>
            <SelectTrigger className="h-[26px] w-auto max-w-[300px] text-xs font-bold">
              <SelectValue placeholder={t("Select Data to Compare")} />
            </SelectTrigger>
            <SelectContent>
              {dataURLs.map(({ key, name }) => (
                <SelectItem
                  key={key}
                  value={key}
                  disabled={key === mainURL && key !== url}>
                  {name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <ColumnDiff main={mainStatus} compare={rows.status} />
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <div className="flex items-center gap-1">
            <Label
              htmlFor={followSwitchId}
              className="text-xs font-light text-muted-foreground">
              {t("Follow selection")}
            </Label>
            <Switch
              id={followSwitchId}
              checked={follow}
              onCheckedChange={setFollow}
            />
          </div>
          {follow && (
            <Select
              value={matchBy}
              onValueChange={(v) => v != null && setMatchBy(v)}
              items={[
                { value: FEATURE_ID, label: t("Match by feature ID") },
                ...matchOptions.map((column) => ({
                  value: column,
                  label: t("Match by {{column}}", { column }),
                })),
              ]}>
              <SelectTrigger className="h-[26px] w-auto max-w-[200px] text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={FEATURE_ID}>
                  {t("Match by feature ID")}
                </SelectItem>
                {matchOptions.map((column) => (
                  <SelectItem key={column} value={column}>
                    {t("Match by {{column}}", { column })}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          {noMatchMessage && (
            <span className="text-warning">{noMatchMessage}</span>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {mapRequest && mainMapOpen && (
            <div className="flex items-center gap-1">
              <Label
                htmlFor={linkSwitchId}
                className="text-xs font-light text-muted-foreground">
                {t("Link maps")}
              </Label>
              <Switch
                id={linkSwitchId}
                checked={mapsLinked}
                onCheckedChange={onMapsLinkedChange}
              />
            </div>
          )}
          <Button
            variant="outline"
            size="sm"
            className="h-[26px] gap-1 text-xs"
            disabled={!fileId}
            onClick={handleShowOnMap}>
            <MapTrifoldIcon size={14} />
            {t("Show on map")}
          </Button>
          <IconButton
            className="h-[26px] w-[26px] shrink-0"
            tooltipText={t("Close Compare")}
            icon={<XIcon weight="light" />}
            onClick={onClose}
          />
        </div>
      </div>
      <div className="min-h-0 flex-1">
        <TableViewer
          rows={rows}
          selectedRow={selectedRow}
          onSingleClick={handleRowSingleClick}
          onDoubleClick={handleRowDoubleClick}
        />
      </div>
      {mapRequest && (
        // Hidden rather than removed while the row's details show, so going
        // back to the map is instant.
        <div className={showDetails ? "hidden" : "mt-2 h-1/2 min-h-0"}>
          <TilesView
            request={mapRequest}
            openError={mapOpenError}
            selectedRow={selectedFeature?._row}
            cameraLink={cameraLink}
            overlay={({ view }) =>
              selectedFeature ? (
                <RowCard
                  feature={selectedFeature}
                  layers={view.layers}
                  onZoomTo={
                    mapControls && canFlyTo(selectedFeature)
                      ? zoomToSelected
                      : undefined
                  }
                  onShowDetails={() => setDetailsOverMap(true)}
                />
              ) : (
                pickedUnloadedRow && (
                  <UnloadedRowCard loadedRows={loadedRowCount} />
                )
              )
            }
            onPickRow={handlePickRow}
            onRetry={handleShowOnMap}
            onControls={setMapControls}
            onClose={() => {
              setDetailsOverMap(false);
              setMapFileId(undefined);
            }}
          />
        </div>
      )}
      {showDetails && (
        <div className="mt-2 flex h-1/2 min-h-0 flex-col border-t pt-2">
          {mapRequest && (
            <Button
              variant="ghost"
              size="sm"
              className="h-6 self-start text-xs"
              onClick={() => setDetailsOverMap(false)}>
              {t("Back to map")}
            </Button>
          )}
          <div className="min-h-0 flex-1">
            {modelsShown && models ? (
              <div className="grid h-full grid-cols-2 gap-2">
                <ModelView
                  title={mainLabel}
                  request={{
                    jobId: debugJobId,
                    fileId: models.mainFileId,
                    row: models.mainRow,
                  }}
                  openError={modelErrors.main}
                  orbitLink={orbitLink}
                  onRetry={() =>
                    requestModel("main", models.mainFileId, models.mainRow)
                  }
                  onBack={() => setModels(undefined)}
                />
                <ModelView
                  title={compareLabel}
                  request={{
                    jobId: debugJobId,
                    fileId: models.fileId,
                    row: models.row,
                  }}
                  openError={modelErrors.compare}
                  orbitLink={orbitLink}
                  onRetry={() =>
                    requestModel("compare", models.fileId, models.row)
                  }
                  onBack={() => setModels(undefined)}
                />
              </div>
            ) : comparing ? (
              <FeatureCompare
                main={mainFeature}
                compare={selectedFeature}
                mainLabel={mainLabel}
                compareLabel={compareLabel}
                onlyDifferences={onlyDifferences}
                onOnlyDifferencesChange={setOnlyDifferences}
                actions={
                  canOpenBothIn3D && (
                    <Button
                      variant="outline"
                      size="sm"
                      className="h-6 gap-1 text-xs"
                      disabled={rendersInFlight > 0}
                      title={
                        rendersInFlight > 0
                          ? t("Wait for the renders in progress to finish")
                          : undefined
                      }
                      onClick={handleOpenBothIn3D}>
                      <CubeIcon size={14} />
                      {t("Open both in 3D")}
                    </Button>
                  )
                }
              />
            ) : followPending ? (
              <BasicBoiler
                text={t("Finding the matching feature…")}
                className="h-full"
              />
            ) : (
              <FeatureDetails feature={selectedFeature} />
            )}
          </div>
        </div>
      )}
    </div>
  );
};

export default memo(ComparePane);
