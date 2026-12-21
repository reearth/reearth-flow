import {
  InfoIcon,
  NutIcon,
  PuzzlePieceIcon,
  QuestionIcon,
} from "@phosphor-icons/react";
import {
  memo,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";

import {
  SchemaForm,
  Button,
  Tabs,
  TabsContent,
  TabsTrigger,
  TabsList,
  FlowLogo,
  Tooltip,
  TooltipTrigger,
  TooltipContent,
  ActionDetails,
} from "@flow/components";
import BasicBoiler from "@flow/components/BasicBoiler";
import type { EditorContext as FieldContext } from "@flow/components/SchemaForm";
import { useNodeSchemaGenerate } from "@flow/hooks";
import { useAction } from "@flow/lib/fetch";
import { useT } from "@flow/lib/i18n";
import i18n from "@flow/lib/i18n/i18n";
import {
  applyDefaults,
  compile,
  isValid,
  validate,
} from "@flow/lib/schemaForm";
import type { FlowSchema } from "@flow/lib/schemaForm";
import type { AwarenessUser, NodeData, NodeParams } from "@flow/types";

import { extractDescriptions } from "../../utils/extractDescriptions";
import type { JsonEditPatch } from "../../utils/paramsJsonPatch";
import { schemasMatch } from "../../utils/schemaFingerprint";

import ParamsJsonEditor from "./ParamsJsonEditor";
import type { JsonBuffer, ParamsJsonEditorHandle } from "./ParamsJsonEditor";
import ParamsViewSwitch from "./ParamsViewSwitch";
import type { ParamsView } from "./ParamsViewSwitch";
import SchemaMigrationView from "./SchemaMigrationView";

/** Valid as the form would judge it: with the schema's defaults filled in. */
const isDataValid = (
  schema: FlowSchema | undefined,
  data: unknown,
  actionName?: string,
) => {
  if (!schema) return true;
  const seeded = applyDefaults(compile(schema, { actionName }), data);
  return isValid(validate(schema, seeded === undefined ? {} : seeded));
};

export type ParamEditorHandle = {
  /** Sends a JSON edit still waiting for the typing pause. */
  flushJson: () => void;
  /** Whether JSON text that does not parse is open or set aside. */
  hasUnparsedJson: () => boolean;
};

type Props = {
  ref?: React.Ref<ParamEditorHandle>;
  readonly?: boolean;
  nodeId: string;
  nodeMeta: NodeData;
  nodeType: string;
  nodeParams?: NodeParams;
  nodeCustomizations?: any;
  fieldFocusMap?: Record<string, AwarenessUser[]>;
  onParamsUpdate: (data: any, changedFieldId?: string) => void;
  onCustomizationsUpdate: (data: any, changedFieldId?: string) => void;
  onParamsJsonPatch: (patches: JsonEditPatch[]) => void;
  onUpdate: (
    nodeId: string,
    updatedParams: any,
    updatedCustomizations: any,
    paramsSchema?: FlowSchema,
  ) => Promise<void>;
  onMigrate: (
    nodeId: string,
    newParams: NodeParams,
    paramsSchema?: FlowSchema,
  ) => void;
  onWorkflowRename?: (id: string, name: string) => void;
  onParamFieldFocus?: (fieldId: string | null) => void;
  onPythonEditorOpen?: (fieldContext: FieldContext) => void;
  onFlowExprEditorOpen?: (fieldContext: FieldContext) => void;
};

const ParamEditor: React.FC<Props> = ({
  ref,
  readonly,
  nodeId,
  nodeMeta,
  nodeParams,
  nodeCustomizations,
  nodeType,
  fieldFocusMap,
  onParamsUpdate,
  onCustomizationsUpdate,
  onParamsJsonPatch,
  onUpdate,
  onMigrate,
  onWorkflowRename,
  onParamFieldFocus,
  onPythonEditorOpen,
  onFlowExprEditorOpen,
}) => {
  const t = useT();
  const { useGetActionById } = useAction(i18n.language);
  const { action: fetchedAction } = useGetActionById(nodeMeta.officialName);

  // Used to generate the customization schema for the node with translations
  const { action: createdAction } = useNodeSchemaGenerate(
    nodeType,
    nodeMeta,
    fetchedAction,
  );

  // Generate UI schema from original schema (before patching) to preserve Expr detection
  const originalSchema = createdAction?.parameter;

  const needsMigration =
    !!createdAction?.parameter &&
    !schemasMatch(nodeMeta.paramsSchema, createdAction.parameter);

  const [migrationComplete, setMigrationComplete] = useState(false);

  const [paramsView, setParamsView] = useState<ParamsView>("form");
  const jsonEditorRef = useRef<ParamsJsonEditorHandle>(null);
  // JSON that did not parse when the editor last closed, for the node it came
  // from. Fixing the text and closing again replaces it with nothing.
  const [jsonBuffer, setJsonBuffer] = useState<{
    nodeId: string;
    buffer: JsonBuffer;
  }>();
  const handleJsonEditorClose = useCallback(
    (buffer: JsonBuffer | undefined) =>
      setJsonBuffer(buffer ? { nodeId, buffer } : undefined),
    [nodeId],
  );

  useEffect(() => {
    setMigrationComplete(false);
    setParamsView("form");
    setJsonBuffer(undefined);
  }, [nodeId]);

  const [isParamsValid, setIsParamsValid] = useState(true);
  const [isCustomizationsValid, setIsCustomizationsValid] = useState(true);

  const handleParamsValidationChange = (isValid: boolean) => {
    setIsParamsValid(isValid);
  };

  const handleCustomizationsValidationChange = (isValid: boolean) => {
    setIsCustomizationsValid(isValid);
  };

  const [activeTab, setActiveTab] = useState(
    createdAction && !createdAction.parameter ? "customizations" : "params",
  );

  useEffect(() => {
    if (activeTab === "params" && createdAction && !createdAction.parameter) {
      setActiveTab("customizations");
    }
  }, [activeTab, createdAction]);

  // Update saves params and customizations together, so both must be valid.
  // The tab on screen reports its own; the others are checked from the data.
  const paramsDataValid = useMemo(
    () =>
      // Params awaiting migration are judged by the migration view, not here.
      (needsMigration && !migrationComplete) ||
      isDataValid(originalSchema, nodeParams, nodeMeta.officialName),
    [
      needsMigration,
      migrationComplete,
      originalSchema,
      nodeParams,
      nodeMeta.officialName,
    ],
  );
  const customizationsDataValid = useMemo(
    () => isDataValid(createdAction?.customizations, nodeCustomizations),
    [createdAction?.customizations, nodeCustomizations],
  );
  // JSON set aside unparsed blocks Update until it is fixed or discarded; while
  // the JSON view is open, its own validity says so.
  const jsonViewOpen = activeTab === "params" && paramsView === "json";
  const hasSetAsideJson = jsonBuffer?.nodeId === nodeId && !jsonViewOpen;
  const canUpdate =
    !hasSetAsideJson &&
    (activeTab === "params" ? isParamsValid : paramsDataValid) &&
    (activeTab === "customizations"
      ? isCustomizationsValid
      : customizationsDataValid);

  useImperativeHandle(
    ref,
    () => ({
      flushJson: () => jsonEditorRef.current?.flush(),
      // An open editor speaks for its own text, which may have been fixed
      // since the set-aside copy was taken.
      hasUnparsedJson: () =>
        jsonEditorRef.current
          ? jsonEditorRef.current.unparsedBuffer() !== undefined
          : jsonBuffer?.nodeId === nodeId,
    }),
    [jsonBuffer, nodeId],
  );

  const setAsideJsonNotice = hasSetAsideJson && (
    <div className="flex min-w-0 items-center gap-2 text-xs text-destructive">
      <p className="truncate">
        {t("JSON with errors is waiting in the JSON view.")}
      </p>
      <Button
        variant="outline"
        size="sm"
        onClick={() => {
          setActiveTab("params");
          setParamsView("json");
        }}>
        {t("Back to JSON")}
      </Button>
      <Button
        variant="ghost"
        size="sm"
        onClick={() => setJsonBuffer(undefined)}>
        {t("Discard")}
      </Button>
    </div>
  );

  const handleUpdate = () => {
    if (!canUpdate) return;
    // The update reads drafts from the document, so an edit still waiting for
    // the typing pause must be written first.
    jsonEditorRef.current?.flush();
    if (nodeType === "subworkflow" && nodeMeta.subworkflowId) {
      onWorkflowRename?.(
        nodeMeta?.subworkflowId,
        nodeCustomizations?.customName || nodeMeta?.officialName,
      );
    }
    onUpdate(nodeId, nodeParams, nodeCustomizations, createdAction?.parameter);
  };

  const handleFormKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (readonly || e.key !== "Enter") return;
    if (
      e.nativeEvent.isComposing ||
      e.shiftKey ||
      e.metaKey ||
      e.ctrlKey ||
      e.altKey
    )
      return;
    if ((e.target as HTMLElement).tagName !== "INPUT") return;
    e.preventDefault();
    handleUpdate();
  };

  const handleMigrate = (newParams: NodeParams) => {
    setMigrationComplete(true);
    onMigrate(nodeId, newParams, createdAction?.parameter);
  };

  const customizationDescriptions = extractDescriptions(
    createdAction?.customizations,
  );
  const paramDescriptions = extractDescriptions(originalSchema);

  return (
    <div className="relative flex h-[60vh] flex-col gap-4">
      <Tabs
        onValueChange={setActiveTab}
        value={activeTab}
        className="flex h-full">
        <TabsList className="mx-2 mb-2 flex h-[calc(100%-0.5rem)] flex-col justify-start gap-2 rounded-xl border border-primary/50 bg-secondary p-2 shadow-md shadow-secondary backdrop-blur-xs">
          {createdAction?.parameter && (
            <TabsTrigger
              className="h-[30px] w-full justify-start gap-2 rounded-xl px-2 py-0.5"
              value="params">
              <PuzzlePieceIcon className="shrink-0" />
              <p>{t("Parameters")}</p>
            </TabsTrigger>
          )}
          <TabsTrigger
            className="h-[30px] w-full justify-start gap-2 rounded-xl px-2 py-0.5"
            value="customizations">
            <NutIcon className="shrink-0" />
            <p>{t("Customizations")}</p>
          </TabsTrigger>
          <TabsTrigger
            className="h-[30px] w-full justify-start gap-2 rounded-xl px-2 py-0.5"
            value="details">
            <InfoIcon className="shrink-0" />
            <p>{t("Details")}</p>
          </TabsTrigger>
        </TabsList>
        <TabsContent
          className="px-4 pb-2"
          value="params"
          render={
            <div
              className="flex size-full min-h-0 min-w-0 flex-col justify-between gap-4"
              onKeyDown={handleFormKeyDown}
            />
          }>
          {createdAction?.parameter && (
            <div className="shrink-0 px-2">
              <div className="mb-1 flex items-center justify-between gap-4">
                <div className="flex min-w-0 items-center gap-1">
                  <p className="truncate text-sm font-bold">
                    {originalSchema?.title ?? t("Parameters")}
                  </p>
                  {Object.keys(paramDescriptions).length > 0 && (
                    <Tooltip>
                      <TooltipTrigger
                        className="cursor-pointer rounded p-1"
                        aria-label={t("Field descriptions")}>
                        <QuestionIcon className="h-5 w-5" weight="thin" />
                      </TooltipTrigger>
                      <TooltipContent
                        side="top"
                        align="start"
                        className="bg-primary">
                        <div className="max-w-75 text-xs text-muted-foreground">
                          {Object.entries(paramDescriptions).map(
                            ([key, value]) => (
                              <div key={key}>
                                <span className="font-medium">{key}:</span>{" "}
                                {String(value)}
                              </div>
                            ),
                          )}
                        </div>
                      </TooltipContent>
                    </Tooltip>
                  )}
                </div>
                <ParamsViewSwitch value={paramsView} onChange={setParamsView} />
              </div>
              <div className="border-b" />
              {originalSchema?.description && (
                <p className="mt-1 text-xs text-muted-foreground">
                  {originalSchema.description}
                </p>
              )}
            </div>
          )}
          {paramsView === "json" && createdAction?.parameter ? (
            <ParamsJsonEditor
              ref={jsonEditorRef}
              key={nodeId}
              readonly={readonly}
              nodeId={nodeId}
              schema={originalSchema}
              actionName={nodeMeta.officialName}
              value={nodeParams}
              // A field edited both in the form and in restored JSON keeps the
              // JSON value once it parses: the later edit wins, as everywhere.
              restore={
                jsonBuffer?.nodeId === nodeId ? jsonBuffer.buffer : undefined
              }
              onClose={handleJsonEditorClose}
              onPatch={onParamsJsonPatch}
              onValidationChange={handleParamsValidationChange}
              fieldFocusMap={fieldFocusMap}
              onFieldFocus={onParamFieldFocus}
            />
          ) : (
            <div className="min-h-0 min-w-0 flex-1 overflow-scroll rounded px-2">
              {!createdAction?.parameter && (
                <BasicBoiler
                  text={t("No Parameters Available")}
                  className="size-4 pt-16 [&>div>p]:text-sm"
                  icon={<FlowLogo className="size-12 text-accent" />}
                />
              )}
              {createdAction && (
                <SchemaForm
                  readonly={readonly}
                  schema={originalSchema}
                  actionName={nodeMeta.officialName}
                  defaultFormData={nodeParams}
                  fieldFocusMap={fieldFocusMap}
                  onFieldFocus={onParamFieldFocus}
                  onChange={onParamsUpdate}
                  onValidationChange={handleParamsValidationChange}
                  onPythonEditorOpen={onPythonEditorOpen}
                  onFlowExprEditorOpen={onFlowExprEditorOpen}
                  hideRootHeading
                />
              )}
            </div>
          )}
          <div className="flex shrink-0 items-center justify-end gap-4">
            {setAsideJsonNotice}
            <Button
              size="lg"
              onClick={handleUpdate}
              disabled={readonly || !canUpdate}>
              {t("Update")}
            </Button>
          </div>
        </TabsContent>
        <TabsContent
          className="px-4 pb-2"
          value="customizations"
          render={
            <div
              className="flex size-full min-h-0 min-w-0 flex-col justify-between gap-4"
              onKeyDown={handleFormKeyDown}
            />
          }>
          <div className="min-h-0 min-w-0 overflow-scroll rounded px-2">
            {!createdAction?.customizations && (
              <BasicBoiler
                text={t("No Customizations Available")}
                className="size-4 pt-16 [&>div>p]:text-sm"
                icon={<FlowLogo className="size-12 text-accent" />}
              />
            )}
            {createdAction && (
              <div>
                <div className="mb-1 flex items-center gap-1">
                  <p className="text-sm font-bold">
                    {t("Customization Options")}
                  </p>
                  <Tooltip>
                    <TooltipTrigger
                      className="cursor-pointer rounded p-1"
                      aria-label={t("Field descriptions")}>
                      <QuestionIcon className="h-5 w-5" weight="thin" />
                    </TooltipTrigger>
                    <TooltipContent
                      side="top"
                      align="start"
                      className="bg-primary">
                      <div className="max-w-75 text-xs text-muted-foreground">
                        {Object.entries(customizationDescriptions).map(
                          ([key, value], index) => (
                            <div key={index}>
                              <span className="font-medium">{key}:</span>{" "}
                              {String(value)}
                            </div>
                          ),
                        )}
                      </div>
                    </TooltipContent>
                  </Tooltip>
                </div>
                <div className="border-b" />
                <SchemaForm
                  readonly={readonly}
                  schema={createdAction?.customizations}
                  defaultFormData={nodeCustomizations}
                  fieldFocusMap={fieldFocusMap}
                  onFieldFocus={onParamFieldFocus}
                  onChange={onCustomizationsUpdate}
                  onValidationChange={handleCustomizationsValidationChange}
                />
              </div>
            )}
          </div>
          <div className="flex shrink-0 items-center justify-end gap-4">
            {setAsideJsonNotice}
            <Button
              size="lg"
              onClick={handleUpdate}
              disabled={readonly || !canUpdate}>
              {t("Update")}
            </Button>
          </div>
        </TabsContent>
        <TabsContent className="w-full px-4" value="details">
          <div className="min-h-32 w-full overflow-scroll rounded">
            {!createdAction && (
              <BasicBoiler
                text={t("No Details Available")}
                className="size-4 pt-16 [&>div>p]:text-sm"
                icon={<FlowLogo className="size-12 text-accent" />}
              />
            )}
            {createdAction && (
              <div className="pr-6 pl-4">
                <ActionDetails action={createdAction} />
              </div>
            )}
          </div>
        </TabsContent>
      </Tabs>

      {needsMigration && !migrationComplete && (
        <div className="absolute inset-0 z-10 rounded bg-background">
          <SchemaMigrationView
            readonly={readonly}
            storedSchema={nodeMeta.paramsSchema}
            storedParams={nodeMeta.params}
            newSchema={originalSchema}
            actionName={nodeMeta.officialName}
            fieldFocusMap={fieldFocusMap}
            onParamFieldFocus={onParamFieldFocus}
            onMigrate={handleMigrate}
            onPythonEditorOpen={onPythonEditorOpen}
            onFlowExprEditorOpen={onFlowExprEditorOpen}
          />
        </div>
      )}
    </div>
  );
};

export default memo(ParamEditor);
