import {
  CaretDownIcon,
  CaretUpIcon,
  CodeIcon,
  ColumnsIcon,
  CornersInIcon,
  CornersOutIcon,
  CubeIcon,
  MapTrifoldIcon,
  EyeIcon,
  MinusIcon,
  XIcon,
} from "@phosphor-icons/react";
import { memo, useCallback, useEffect, useRef, useState } from "react";

import {
  Button,
  IconButton,
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@flow/components";
import type { MapControls } from "@flow/components/visualizations/TilesViewer";
import { createCameraLink } from "@flow/components/visualizations/TilesViewer/cameraLink";
import { useT } from "@flow/lib/i18n";
import { cn } from "@flow/lib/utils";

import ComparePane from "./ComparePane";
import DebugLogs from "./DebugLogs";
import useHooks from "./hooks";
import ModelView from "./ModelView";
import OutputDataDownload from "./OutputDataDownload";
import TableViewer from "./TableViewer";
import FeatureDetails from "./TableViewer/FeatureDetails";
import TilesView from "./TilesView";
import { canFlyTo, flyTargetOf } from "./TilesView/flyTarget";
import RowCard from "./TilesView/RowCard";
import UnloadedRowCard from "./TilesView/UnloadedRowCard";

const DebugPanel: React.FC = () => {
  const {
    debugJobId,
    isDebugJobActive,
    compareOpen,
    canCompare,
    handleToggleCompare,
    handleCloseCompare,
    mapsLinked,
    setMapsLinked,
    mainURL,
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
  } = useHooks();
  const t = useT();
  const [tabValue, setTabValue] = useState("debug-logs");

  // Both panes' maps join this link, so with compare open they move together.
  const [cameraLink] = useState(createCameraLink);
  useEffect(() => cameraLink.setEnabled(mapsLinked), [cameraLink, mapsLinked]);

  // With the map open, the selected row shows as a card over it; its full
  // details take the map's place until the user goes back to it.
  const [rowOverMap, setRowOverMap] = useState(false);
  const [mapControls, setMapControls] = useState<MapControls>();
  const mapControlsRef = useRef(mapControls);
  useEffect(() => {
    mapControlsRef.current = mapControls;
  }, [mapControls]);

  // Flies the map to a row, where its coordinates place it on the globe. The
  // map open once the target is worked out is the one flown, if any.
  const flyToRow = useCallback((row: any) => {
    flyTargetOf(row)
      .then((target) => {
        if (target) mapControlsRef.current?.flyTo(target);
      })
      .catch((error) => {
        console.warn("Failed to place the row on the map:", error);
      });
  }, []);
  const flyOnLoadRow = useRef<number | null>(null);
  useEffect(() => {
    const pending = flyOnLoadRow.current;
    if (pending === null) return;
    if (pending !== selectedRow) {
      flyOnLoadRow.current = null;
      return;
    }
    if (selectedFeature?._row === pending) {
      flyOnLoadRow.current = null;
      flyToRow(selectedFeature);
    }
  }, [selectedRow, selectedFeature, flyToRow]);

  const hasSelection = selectedRow !== null;
  const showingRowOverMap = rowOverMap && hasSelection;
  // Once nothing is selected, the next row starts on the map again.
  const [hadSelection, setHadSelection] = useState(hasSelection);
  if (hadSelection !== hasSelection) {
    setHadSelection(hasSelection);
    if (!hasSelection) setRowOverMap(false);
  }

  // The selected row, as its details or as a 3D model.
  const renderRowDetails = (onBack?: () => void) =>
    modelViewRequest ? (
      <ModelView
        request={modelViewRequest}
        openError={modelViewOpenError}
        onRetry={handleOpenIn3D}
        onBack={handleCloseModelView}
      />
    ) : (
      <FeatureDetails
        feature={selectedFeature}
        back={onBack && { label: t("Back to map"), onClick: onBack }}
        actions={
          canOpenIn3D && (
            <Button
              variant="outline"
              size="sm"
              className="h-7 gap-1 text-xs"
              onClick={handleOpenIn3D}>
              <CubeIcon size={14} />
              {t("Open in 3D")}
            </Button>
          )
        }
      />
    );

  const hasSwitchedToViewerRef = useRef(false);
  const debugJobIdRef = useRef(debugJobId);

  useEffect(() => {
    if (debugJobId !== debugJobIdRef.current) {
      debugJobIdRef.current = debugJobId;
    }
  }, [debugJobId]);

  useEffect(() => {
    if (dataURLs && !hasSwitchedToViewerRef.current) {
      setTabValue("debug-viewer");
      hasSwitchedToViewerRef.current = true;
    }

    if (!dataURLs) {
      setTabValue("debug-logs");
      hasSwitchedToViewerRef.current = false;
    }
  }, [dataURLs]);

  return debugJobId ? (
    <div
      className={`absolute bottom-2 z-30 ${fullscreenDebug ? "" : "left-1/2 -translate-x-1/2"}`}>
      <div
        className={`${fullscreenDebug ? "fixed inset-0" : ""} flex items-end`}>
        <Tabs
          className={`pointer-events-auto z-30 border border-border bg-secondary/70 p-1 shadow-md shadow-[black]/10 backdrop-blur  transition-all dark:border-primary dark:shadow-secondary ${minimized ? "h-[42px] w-[92vw] rounded-xl" : fullscreenDebug ? "h-[100vh] w-[100vw] rounded-none" : expanded ? "h-[65vh] w-[99vw] rounded-xl" : "h-[45vh] w-[92vw] rounded-xl"}`}
          value={tabValue}
          defaultValue="debug-logs"
          onValueChange={setTabValue}>
          <div
            className="relative flex justify-between"
            onDoubleClick={handleExpand}>
            <div className="flex w-fit items-center">
              <TabsList className="gap-2">
                <TabsTrigger
                  className="group h-8 gap-1 border border-transparent bg-card font-light data-active:border-logo/40 dark:font-thin"
                  value="debug-logs"
                  onClick={handleTabChange}>
                  <CodeIcon className="group-data-active:fill-logo" />
                  <p className="text-sm select-none">{t("Workflow Logs")}</p>
                </TabsTrigger>
                <TabsTrigger
                  className="group h-8 gap-1 border border-transparent bg-card font-light data-active:border-logo/40 dark:font-thin"
                  value="debug-viewer"
                  disabled={!dataURLs?.length}
                  onClick={handleTabChange}>
                  <EyeIcon className="group-data-active:fill-logo" />
                  <p className="text-sm select-none">{t("Data Preview")}</p>
                </TabsTrigger>
              </TabsList>
              <div className="ml-2 h-full w-1 border-l" />
              <OutputDataDownload
                outputData={outputDataForDownload}
                archiveName={archiveName}
              />
            </div>
            {/* <div className="absolute left-1/2 mr-[120px] flex h-full translate-x-1/2 items-center justify-center gap-2">
            <TerminalIcon />
            <p className="text-sm font-thin select-none">{t("Debug Run")}</p>
          </div> */}
            <div className="flex items-center">
              {!fullscreenDebug && (
                <IconButton
                  className="h-8 cursor-pointer rounded hover:bg-primary"
                  icon={
                    minimized ? (
                      <CaretUpIcon weight="light" />
                    ) : (
                      <MinusIcon weight="light" />
                    )
                  }
                  onClick={handleMinimize}
                />
              )}
              {!minimized && !fullscreenDebug && (
                <IconButton
                  className="h-8 cursor-pointer rounded hover:bg-primary"
                  icon={
                    expanded ? (
                      <CaretDownIcon weight="light" />
                    ) : (
                      <CaretUpIcon weight="light" />
                    )
                  }
                  onClick={handleExpand}
                />
              )}
              {!minimized && (
                <IconButton
                  className="h-8 cursor-pointer rounded hover:bg-primary"
                  icon={
                    fullscreenDebug ? (
                      <CornersInIcon weight="light" />
                    ) : (
                      <CornersOutIcon weight="light" />
                    )
                  }
                  onClick={handleFullscreenExpand}
                />
              )}
            </div>
          </div>
          <TabsContent
            value="debug-logs"
            className="h-[calc(100%-30px)] overflow-scroll"
            keepMounted={
              debugJobIdRef.current !== debugJobId ? undefined : true
            }
            hidden={tabValue !== "debug-logs"}>
            <DebugLogs
              debugJobId={debugJobId}
              isJobActive={isDebugJobActive}
              onExitFullscreen={handleFullscreenExit}
            />
          </TabsContent>
          {dataURLs && (
            <TabsContent
              value="debug-viewer"
              keepMounted={true}
              hidden={tabValue !== "debug-viewer"}
              className="h-[calc(100%-32px)] overflow-hidden">
              <ResizablePanelGroup orientation="horizontal">
                {/* The compare pane sits beside everything the main port
                    shows, so opening it leaves the main view mounted. */}
                <ResizablePanel id="debug-main" defaultSize="55%" minSize="25%">
                  <ResizablePanelGroup orientation="horizontal">
                    {/* Sizes are strings because a bare number means pixels.
                        Each panel has an id because the ones beside the table
                        come and go. */}
                    <ResizablePanel
                      id="debug-table"
                      defaultSize="60%"
                      minSize="20%"
                      className="flex flex-col">
                      <div className="flex flex-wrap items-center justify-between gap-2 py-2">
                        <Select
                          defaultValue={dataURLs[0].key}
                          value={selectedDataURL}
                          onValueChange={(v) =>
                            v != null && handleSelectedDataChange(v)
                          }
                          items={dataURLs.map(({ key, name }) => ({
                            value: key,
                            label: name,
                          }))}>
                          <SelectTrigger className="h-[26px] w-auto max-w-[300px] text-xs font-bold">
                            <SelectValue
                              placeholder={t("Select Data to Preview")}
                            />
                          </SelectTrigger>
                          <SelectContent>
                            {dataURLs.map(({ key, name }) => (
                              <SelectItem
                                key={key}
                                value={key}
                                className="group relative z-0 pr-8">
                                {name}
                                <IconButton
                                  icon={<XIcon weight="light" />}
                                  variant={"default"}
                                  className="absolute top-1/2 right-2 z-50 h-4 w-4 -translate-y-1/2 bg-accent opacity-0 transition-opacity group-hover:opacity-100 hover:text-destructive"
                                  onPointerDown={(e) => {
                                    e.preventDefault();
                                    e.stopPropagation();
                                    handleRemoveDataURL(key);
                                  }}
                                />
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                        <div className="flex items-center gap-2 pr-1">
                          <Button
                            variant="outline"
                            size="sm"
                            className="h-[26px] gap-1 text-xs"
                            disabled={!canShowOnMap}
                            onClick={handleShowOnMap}>
                            <MapTrifoldIcon size={14} />
                            {t("Show on map")}
                          </Button>
                          <Button
                            variant={compareOpen ? "default" : "outline"}
                            size="sm"
                            className="h-[26px] gap-1 text-xs"
                            disabled={!canCompare}
                            onClick={handleToggleCompare}>
                            <ColumnsIcon size={14} />
                            {t("Compare")}
                          </Button>
                        </div>
                      </div>
                      <div className="min-h-0 flex-1">
                        <TableViewer
                          rows={rows}
                          selectedRow={selectedRow}
                          onSingleClick={handleRowSingleClick}
                          onDoubleClick={(row) => {
                            handleRowDoubleClick(row);
                            if (!mapViewRequest) {
                              flyOnLoadRow.current = null;
                            } else if (selectedFeature?._row === row._row) {
                              flyOnLoadRow.current = null;
                              flyToRow(selectedFeature);
                            } else {
                              flyOnLoadRow.current = row._row;
                            }
                          }}
                        />
                      </div>
                    </ResizablePanel>
                    {(mapViewRequest || hasSelection) && (
                      <>
                        {!minimized && (
                          <ResizableHandle className="mx-2 w-1" withHandle />
                        )}
                        <ResizablePanel
                          id="debug-details"
                          defaultSize="40%"
                          minSize="20%">
                          {mapViewRequest ? (
                            <>
                              {/* Hidden rather than removed while the row's
                              details show, so going back is instant. */}
                              <div
                                className={cn(
                                  "h-full",
                                  showingRowOverMap && "hidden",
                                )}>
                                <TilesView
                                  request={mapViewRequest}
                                  openError={mapViewOpenError}
                                  selectedRow={selectedFeature?._row}
                                  overlay={({ view }) =>
                                    selectedFeature ? (
                                      <RowCard
                                        feature={selectedFeature}
                                        layers={view.layers}
                                        onZoomTo={
                                          mapControls &&
                                          canFlyTo(selectedFeature)
                                            ? () => flyToRow(selectedFeature)
                                            : undefined
                                        }
                                        onShowDetails={() =>
                                          setRowOverMap(true)
                                        }
                                        onOpenIn3D={
                                          canOpenIn3D
                                            ? () => {
                                                setRowOverMap(true);
                                                handleOpenIn3D();
                                              }
                                            : undefined
                                        }
                                      />
                                    ) : (
                                      pickedUnloadedRow && (
                                        <UnloadedRowCard
                                          loadedRows={loadedRowCount}
                                        />
                                      )
                                    )
                                  }
                                  onPickRow={handlePickRow}
                                  onRetry={handleShowOnMap}
                                  onControls={setMapControls}
                                  cameraLink={cameraLink}
                                  onClose={() => {
                                    setRowOverMap(false);
                                    handleCloseMap();
                                  }}
                                />
                              </div>
                              {showingRowOverMap &&
                                renderRowDetails(() => setRowOverMap(false))}
                            </>
                          ) : (
                            renderRowDetails()
                          )}
                        </ResizablePanel>
                      </>
                    )}
                  </ResizablePanelGroup>
                </ResizablePanel>
                {compareOpen && (
                  <>
                    {!minimized && (
                      <ResizableHandle className="mx-2 w-1" withHandle />
                    )}
                    <ResizablePanel
                      id="debug-compare"
                      defaultSize="45%"
                      minSize="25%">
                      <ComparePane
                        debugJobId={debugJobId}
                        dataURLs={dataURLs}
                        mainURL={mainURL}
                        mainStatus={rows.status}
                        mainFeature={selectedFeature}
                        mainMapOpen={!!mapViewRequest}
                        cameraLink={cameraLink}
                        mapsLinked={mapsLinked}
                        onMapsLinkedChange={setMapsLinked}
                        onClose={handleCloseCompare}
                      />
                    </ResizablePanel>
                  </>
                )}
              </ResizablePanelGroup>
            </TabsContent>
          )}
        </Tabs>
      </div>
    </div>
  ) : null;
};

export default memo(DebugPanel);
