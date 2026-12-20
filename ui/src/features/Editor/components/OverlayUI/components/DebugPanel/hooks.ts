import type { MouseEvent } from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { featureRowsClient, useFeatureRows } from "@flow/lib/featureRows";
import type { FeatureTableRow } from "@flow/lib/featureRows";
import {
  IntermediateDataViewError,
  useIntermediateDataView,
} from "@flow/lib/gql/intermediateDataView";
import { useJob } from "@flow/lib/gql/job";
import { useSubscription } from "@flow/lib/gql/subscriptions/useSubscription";
import { useDebugRunJob } from "@flow/lib/indexedDB";
import { fileIdFromIntermediateDataUrl } from "@flow/lib/intermediateData";
import { useCurrentProject } from "@flow/stores";
import { toArtifactFiles } from "@flow/utils";
import { intermediateDataTransform } from "@flow/utils/jsonl/transformIntermediateData";

export default () => {
  const [fullscreenDebug, setFullscreenDebug] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [minimized, setMinimized] = useState(false);
  const prevSelectedDataURLRef = useRef<string | undefined>(undefined);

  const [currentProject] = useCurrentProject();

  const { debugJob: debugJobState, updateDebugJob } = useDebugRunJob(
    currentProject?.id,
  );
  const debugJobId = debugJobState?.jobId;

  const { useGetJob } = useJob();

  const { job: debugJob } = useGetJob(debugJobState?.jobId ?? "");

  const outputURLs = useMemo(() => debugJob?.outputURLs, [debugJob]);

  // Reads the same cache the debug action bar's subscription populates, so this
  // costs no extra socket. Only used to decide whether the diagnostics console
  // should poll — the status enum itself carries no diagnostics.
  const { data: realTimeJobStatus } = useSubscription(
    "GetSubscribedJobStatus",
    debugJobId,
    !debugJobId,
  );

  const isDebugJobActive = useMemo(() => {
    const status = realTimeJobStatus ?? debugJob?.status;
    return status === "running" || status === "queued";
  }, [realTimeJobStatus, debugJob?.status]);

  // Separate intermediate data URLs (for dropdown) from output data URLs (for download)
  const dataURLs = useMemo(() => {
    const urls: { key: string; name: string; fileId?: string }[] = [];
    if (debugJobState?.selectedIntermediateData) {
      debugJobState.selectedIntermediateData.forEach((selectedData) => {
        urls.push({
          key: selectedData.url,
          fileId:
            selectedData.fileId ??
            fileIdFromIntermediateDataUrl(selectedData.url),
          name:
            selectedData.displayName ||
            selectedData.url.split("/").pop() ||
            selectedData.url,
        });
      });
    }
    // Remove output data from dropdown - now handled separately
    return urls.length ? urls : undefined;
  }, [debugJobState?.selectedIntermediateData]);

  // Separate output data for download functionality. The server hands the job's
  // artifacts over as a flat list of URLs, so the folder a writer with `groupBy`
  // set created is read back out of the URLs.
  const outputDataForDownload = useMemo(
    () => (outputURLs ? toArtifactFiles(outputURLs) : undefined),
    [outputURLs],
  );

  // What "Download all" suggests calling the archive: the project's name, or
  // the job's id when the project has none.
  const archiveName = currentProject?.name || `job_${debugJobId}`;

  const selectedDataURL = useMemo(() => {
    if (!debugJobState?.focusedIntermediateData) return undefined;
    return debugJobState.focusedIntermediateData;
  }, [debugJobState?.focusedIntermediateData]);

  const handleSelectedDataChange = (url: string) => {
    if (debugJobState?.focusedIntermediateData !== url) {
      updateDebugJob((job) => job && { ...job, focusedIntermediateData: url });
      setMinimized(false);
      prevSelectedDataURLRef.current = debugJobState?.focusedIntermediateData;
    }
  };

  // The port the table shows: the focused one, or else the first.
  const metadataUrl =
    selectedDataURL ?? (dataURLs?.length ? dataURLs[0].key : "");

  // The port the table shows, as the API names it.
  const focusedFileId = useMemo(() => {
    const selection = debugJobState?.selectedIntermediateData?.find(
      (data) => data.url === metadataUrl,
    );
    return selection?.fileId ?? fileIdFromIntermediateDataUrl(metadataUrl);
  }, [debugJobState?.selectedIntermediateData, metadataUrl]);

  useEffect(() => {
    const client = featureRowsClient();
    return () => client.clear();
  }, [debugJobId]);

  const rows = useFeatureRows(metadataUrl);
  const { readLine } = rows;
  const loadedRowCount = rows.status?.rowCount ?? 0;
  const session = rows.status?.session ?? 0;

  const [selection, setSelection] = useState<{
    url: string;
    row: number;
  } | null>(null);
  const selectedRow = selection?.url === metadataUrl ? selection.row : null;
  const selectRow = useCallback(
    (row: number | null) =>
      setSelection(row === null ? null : { url: metadataUrl, row }),
    [metadataUrl],
  );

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
      if (!feature) return;
      setLoadedFeature({
        url: metadataUrl,
        session,
        row: selectedRow,
        feature,
      });
    });
    return () => {
      cancelled = true;
    };
  }, [metadataUrl, readLine, selectedRow, selectedRowLoaded, session]);

  const selectedFeature =
    selectedRow !== null &&
    loadedFeature?.url === metadataUrl &&
    loadedFeature.session === session &&
    loadedFeature.row === selectedRow
      ? loadedFeature.feature
      : null;

  const handleExpand = () => {
    setExpanded((prev) => !prev);
  };

  const handleMinimize = (e: MouseEvent) => {
    e.stopPropagation();
    setMinimized((prev) => !prev);
  };

  const handleTabChange = () => {
    if (minimized) {
      setMinimized(false);
    }
  };

  const handleFullscreenExpand = () => {
    setFullscreenDebug((prev) => !prev);
  };

  const handleFullscreenExit = useCallback(() => setFullscreenDebug(false), []);

  // A second port shown beside the main one, which opens with the panel
  // expanded. It hides while fewer than two ports are selected, and closes when a new run starts.
  const [compareFor, setCompareFor] = useState<string | null>(null);
  // Whether the two panes' maps move together; off again each time compare opens.
  const [mapsLinked, setMapsLinked] = useState(false);
  const canCompare = (dataURLs?.length ?? 0) >= 2;
  const compareOpen = canCompare && !!debugJobId && compareFor === debugJobId;
  const handleToggleCompare = useCallback(() => {
    if (!compareOpen) {
      setExpanded(true);
      setMinimized(false);
      setMapsLinked(false);
    }
    setCompareFor(compareOpen ? null : (debugJobId ?? null));
  }, [compareOpen, debugJobId]);
  const handleCloseCompare = useCallback(() => setCompareFor(null), []);

  const { requestView } = useIntermediateDataView();

  // The row a 3D model was opened for. The pane shows the model only while
  // that row is still the selected one; selecting another shows its details,
  // and the render goes on in the background.
  const [modelView, setModelView] = useState<{
    fileId: string;
    row: number;
  } | null>(null);
  const [modelViewOpenError, setModelViewOpenError] =
    useState<IntermediateDataViewError>();

  const featureRow: number | undefined = selectedFeature?._row;

  const modelViewRequest = useMemo(
    () =>
      debugJobId &&
      modelView &&
      modelView.fileId === focusedFileId &&
      modelView.row === featureRow
        ? { jobId: debugJobId, fileId: modelView.fileId, row: modelView.row }
        : undefined,
    [debugJobId, modelView, focusedFileId, featureRow],
  );

  // A 3D model needs 3D geometry somewhere on the globe; anything else would
  // only come back with nothing to show.
  const canOpenIn3D =
    !!debugJobId &&
    !!focusedFileId &&
    featureRow !== undefined &&
    !!selectedFeature?._values?.geometrySummary?.has3DWithCrs;

  const handleOpenIn3D = useCallback(() => {
    if (!debugJobId || !focusedFileId || featureRow === undefined) return;
    setModelView({ fileId: focusedFileId, row: featureRow });
    setModelViewOpenError(undefined);
    requestView({ jobId: debugJobId, fileId: focusedFileId, row: featureRow })
      // A render that was asked for keeps its outcome in the view's own
      // state. Only one that could not be asked for at all needs keeping here.
      .catch((err: unknown) => {
        if (
          err instanceof IntermediateDataViewError &&
          err.kind === "tooManyRenders"
        ) {
          setModelViewOpenError(err);
        }
      });
  }, [debugJobId, focusedFileId, featureRow, requestView]);

  const handleCloseModelView = useCallback(() => setModelView(null), []);

  // The port's full view, as tiles. Open for the port it was asked of.
  const [mapView, setMapView] = useState<{ fileId: string } | null>(null);
  const [mapViewOpenError, setMapViewOpenError] =
    useState<IntermediateDataViewError>();

  const mapViewRequest = useMemo(
    () =>
      debugJobId && mapView && mapView.fileId === focusedFileId
        ? { jobId: debugJobId, fileId: mapView.fileId }
        : undefined,
    [debugJobId, mapView, focusedFileId],
  );

  const canShowOnMap = !!debugJobId && !!focusedFileId;

  const handleShowOnMap = useCallback(() => {
    if (!debugJobId || !focusedFileId) return;
    setMapView({ fileId: focusedFileId });
    setMapViewOpenError(undefined);
    requestView({ jobId: debugJobId, fileId: focusedFileId }).catch(
      (err: unknown) => {
        if (
          err instanceof IntermediateDataViewError &&
          err.kind === "tooManyRenders"
        ) {
          setMapViewOpenError(err);
        }
      },
    );
  }, [debugJobId, focusedFileId, requestView]);

  const handleCloseMap = useCallback(() => setMapView(null), []);

  // Whether the last feature picked on the map is one the table has not
  // loaded, so its row cannot be shown. Cleared by the next pick or row click.
  const [pickedUnloadedRow, setPickedUnloadedRow] = useState(false);

  const handlePickRow = useCallback(
    (row: number | null) => {
      const loaded = row !== null && row < loadedRowCount;
      setPickedUnloadedRow(row !== null && !loaded);
      selectRow(loaded ? row : null);
    },
    [loadedRowCount, selectRow],
  );

  // Clicking the selected row again clears the selection, which also closes
  // the details pane.
  const handleRowSingleClick = useCallback(
    (row: FeatureTableRow) => {
      setPickedUnloadedRow(false);
      selectRow(row._row === selectedRow ? null : row._row);
    },
    [selectRow, selectedRow],
  );

  const handleRowDoubleClick = useCallback(
    (row: FeatureTableRow) => selectRow(row._row),
    [selectRow],
  );

  const handleRemoveDataURL = useCallback(
    async (urlToRemove: string) => {
      await updateDebugJob((job) => {
        if (!job) return job;

        const currentData = job.selectedIntermediateData ?? [];
        const removedIndex = currentData.findIndex(
          (sid) => sid.url === urlToRemove,
        );
        const filtered = currentData.filter((sid) => sid.url !== urlToRemove);

        // Focus the next URL, or the previous one if the last was removed.
        let focusedIntermediateData = job.focusedIntermediateData;
        if (focusedIntermediateData === urlToRemove) {
          focusedIntermediateData =
            removedIndex >= 0
              ? (filtered[removedIndex] ?? filtered[removedIndex - 1])?.url
              : undefined;
        }

        return {
          ...job,
          selectedIntermediateData: filtered,
          focusedIntermediateData,
        };
      });

      if (debugJobState?.focusedIntermediateData === urlToRemove) {
        prevSelectedDataURLRef.current = undefined;
      }
    },
    [debugJobState?.focusedIntermediateData, updateDebugJob],
  );

  return {
    debugJobId,
    isDebugJobActive,
    compareOpen,
    canCompare,
    handleToggleCompare,
    handleCloseCompare,
    mapsLinked,
    setMapsLinked,
    mainURL: metadataUrl,
    fullscreenDebug,
    expanded,
    minimized,
    selectedDataURL,
    dataURLs,
    outputDataForDownload,
    archiveName,
    rows,
    selectedRow,
    selectedFeature,
    canOpenIn3D,
    modelViewRequest,
    modelViewOpenError,
    handleOpenIn3D,
    handleCloseModelView,
    canShowOnMap,
    mapViewRequest,
    mapViewOpenError,
    handleShowOnMap,
    handleCloseMap,
    handlePickRow,
    pickedUnloadedRow,
    loadedRowCount,
    handleFullscreenExpand,
    handleFullscreenExit,
    handleExpand,
    handleMinimize,
    handleTabChange,
    handleSelectedDataChange,
    handleRemoveDataURL,
    handleRowSingleClick,
    handleRowDoubleClick,
  };
};

export function toSelectedFeature(text: string, row: number) {
  let parsed: any;
  try {
    parsed = JSON.parse(text);
  } catch {
    return null;
  }
  let feature: any;
  try {
    feature = intermediateDataTransform(parsed);
  } catch (error) {
    console.warn("Failed to transform feature:", error);
    feature = { id: parsed.id, properties: parsed.attributes };
  }
  return {
    id: JSON.stringify(feature.id || row),
    _row: row,
    // The feature's own id, as the file holds it, to match it in another port.
    _featureId: feature.id,
    _values: {
      geometry: feature.geometry ?? {},
      attributes: feature.properties ?? {},
      geometrySummary: feature.geometrySummary,
    },
  };
}
