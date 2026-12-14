import type {
  DeploymentFragment,
  NamedSnapshotFragment,
  ProjectFragment,
  ProjectVisibility as GraphqlProjectVisibility,
  JobFragment,
  JobStatus as GraphqlJobStatus,
  ArchiveExtractionStatus as GraphqlArchiveExtractionStatus,
  TriggerFragment,
  ProjectDocumentFragment,
  ProjectSnapshotMetadataFragment,
  ParameterFragment,
  AssetFragment,
  WorkspaceFragment,
  CmsProjectFragment,
  CmsModelFragment,
  CmsItemFragment,
  CmsAssetFragment,
  UserFacingLogFragment,
  CmsVisibility as GraphqlCmsVisibility,
  CmsSchemaFieldType as GraphQlCmsSchemaFieldType,
  UserFacingLogLevel as GraphqlUserFacingLogLevel,
  WorkerConfigFragment,
  ParameterType,
  ProjectSnapshotFragment,
  DiagnosticFragment,
  IntermediateDataViewFragment,
  IntermediateDataViewFormat as GraphqlIntermediateDataViewFormat,
  IntermediateDataViewShape as GraphqlIntermediateDataViewShape,
  IntermediateDataViewStatus as GraphqlIntermediateDataViewStatus,
  VariableInput,
  RunParameterInput,
} from "@flow/lib/gql/__gen__/plugins/graphql-request";
import type {
  Deployment,
  Job,
  JobStatus,
  Project,
  ProjectVisibility,
  Role,
  Trigger,
  ProjectDocument,
  ProjectSnapshotMeta,
  NamedSnapshot,
  VarType,
  AnyWorkflowVariable,
  Workspace,
  Member,
  Asset,
  ProjectSnapshot,
  ArchiveExtractionStatus,
  CmsProject,
  CmsVisibility,
  CmsModel,
  CmsItem,
  CmsSchemaField,
  CmsSchemaFieldType,
  CmsAsset,
  UserFacingLog,
  WorkerConfig,
  Diagnostic,
  IntermediateDataView,
  IntermediateDataViewFormat,
  IntermediateDataViewShape,
  IntermediateDataViewStatus,
  Variable,
} from "@flow/types";
import { UserFacingLogLevel } from "@flow/types";
import { formatDate, formatFileSize } from "@flow/utils";

export const toProject = (project: ProjectFragment): Project => ({
  id: project.id,
  name: project.name,
  createdAt: project.createdAt,
  updatedAt: project.updatedAt,
  createdById: project.createdById ?? undefined,
  updatedById: project.updatedById ?? undefined,
  description: project.description,
  workspaceId: project.workspaceId,
  sharedToken: project.sharedToken ?? undefined,
  deployment: project.deployment ? toDeployment(project.deployment) : undefined,
  isLocked: project.isLocked,
  alias: project.alias,
  visibility: toProjectVisibility(project.visibility),
  readme: project.readme,
  license: project.license,
  topics: project.topics,
  starCount: project.starCount,
  starred: project.starred,
});

export const toProjectVisibility = (
  visibility: GraphqlProjectVisibility,
): ProjectVisibility => (visibility === "PRIVATE" ? "private" : "public");

export const toGqlProjectVisibility = (
  visibility: ProjectVisibility,
): GraphqlProjectVisibility =>
  visibility === "private" ? "PRIVATE" : "PUBLIC";

export const toWorkspace = (workspace: WorkspaceFragment): Workspace => ({
  id: workspace.id,
  name: workspace.name,
  alias: workspace.alias,
  personal: workspace.personal,
  photoURL: workspace.metadata.photoURL ?? undefined,
  members: workspace.members.map((m): Member => ({
    userId: m.userId,
    role: m.role as Role,
    user: m.user
      ? {
          id: m.user?.id,
          name: m.user?.name,
          email: m.user?.email,
          photoURL: m.user?.metadata.photoURL ?? undefined,
        }
      : undefined,
  })),
});

export const toDeployment = (deployment: DeploymentFragment): Deployment => ({
  id: deployment.id,
  workspaceId: deployment.workspaceId,
  projectId: deployment.projectId,
  projectName: deployment.project?.name,
  workflowUrl: deployment.workflowUrl,
  description: deployment.description ?? undefined,
  version: deployment.version,
  createdAt: formatDate(deployment.createdAt),
  updatedAt: formatDate(deployment.updatedAt),
  parameters: deployment.parameters.map(toWorkflowVariable),
});

export const toTrigger = (trigger: TriggerFragment): Trigger => ({
  id: trigger.id,
  deploymentId: trigger.deploymentId,
  deployment: toDeployment(trigger.deployment),
  workspaceId: trigger.workspaceId,
  createdAt: trigger.createdAt,
  updatedAt: trigger.updatedAt,
  lastTriggered: trigger.lastTriggered ?? undefined,
  eventSource: trigger.eventSource,
  enabled: trigger.enabled,
  authTokenHint: trigger.authTokenHint ?? undefined,
  timeInterval: trigger.timeInterval ?? undefined,
  description: trigger.description ?? undefined,
  variables: toVariables(trigger.variables),
  lastRefusal: trigger.lastRefusal
    ? {
        refusedAt: trigger.lastRefusal.refusedAt,
        code: trigger.lastRefusal.code,
        retryUntil: trigger.lastRefusal.retryUntil ?? undefined,
      }
    : undefined,
});

// category/severity/effectiveDisposition stay as the strings the engine sent:
// they are not enums, and an unrecognised value has to reach the screen rather
// than be coerced into something we happen to know about.
export const toDiagnostic = (diagnostic: DiagnosticFragment): Diagnostic => ({
  code: diagnostic.code,
  category: diagnostic.category,
  severity: diagnostic.severity,
  effectiveDisposition: diagnostic.effectiveDisposition ?? undefined,
  nodeId: diagnostic.nodeId ?? undefined,
  actionType: diagnostic.actionType ?? undefined,
  featureId: diagnostic.featureId ?? undefined,
  message: diagnostic.message,
  help: diagnostic.help ?? undefined,
  aggregatedCount: diagnostic.aggregatedCount ?? undefined,
  sampleFeatureIds: diagnostic.sampleFeatureIds ?? undefined,
});

// The values a run used, typed as the UI types its variables.
export const toVariables = (
  variables: { key: string; type: ParameterType; value: any }[],
): Variable[] =>
  variables.map((v) => ({ ...v, type: toUserParamVarType(v.type) }));

// A job with no variables selected leaves them unset, so the caller can tell
// "not loaded" from "the run used none".
export const toJob = (
  job: JobFragment & {
    variables?: { key: string; type: ParameterType; value: any }[];
  },
): Job => ({
  id: job.id,
  deploymentId: job.deployment?.id,
  deploymentDescription: job.deployment?.description,
  workspaceId: job.workspaceId,
  status: toJobStatus(job.status),
  startedAt: job.startedAt,
  completedAt: job.completedAt,
  outputURLs: job.outputURLs ?? undefined,
  userFacingLogsURL: job.userFacingLogsURL ?? undefined,
  variables: job.variables ? toVariables(job.variables) : undefined,
  runById: job.runById ?? undefined,
  triggerId: job.triggerId ?? undefined,
  triggerDescription: job.trigger?.description,
});

export const toUserFacingLog = (log: UserFacingLogFragment): UserFacingLog => ({
  jobId: log.jobId,
  timestamp: log.timestamp,
  message: log.message,
  nodeId: log.nodeId ?? undefined,
  nodeName: log.nodeName ?? undefined,
  level: toUserFacingLogLevel(log.level),
});

export const toProjectSnapShotMeta = (
  projectSnapshot: ProjectSnapshotMetadataFragment,
): ProjectSnapshotMeta => ({
  timestamp: projectSnapshot.timestamp,
  version: projectSnapshot.version,
});

export const toProjectDocument = (
  projectDocument: ProjectDocumentFragment,
): ProjectDocument => ({
  id: projectDocument.id,
  timestamp: projectDocument.timestamp,
  version: projectDocument.version,
  updates: projectDocument.updates,
});

export const toProjectSnapShot = (
  projectSnapshot: ProjectSnapshotFragment,
): ProjectSnapshot => ({
  timestamp: projectSnapshot.timestamp,
  version: projectSnapshot.version ?? undefined,
  updates: projectSnapshot.updates,
});

export const toAsset = (asset: AssetFragment): Asset => ({
  id: asset.id,
  workspaceId: asset.workspaceId,
  createdAt: formatDate(asset.createdAt),
  fileName: asset.fileName,
  size: formatFileSize(asset.size),
  contentType: asset.contentType,
  name: asset.name,
  url: asset.url,
  uuid: asset.uuid,
  flatFiles: asset.flatFiles,
  public: asset.public,
  archiveExtractionStatus: asset.archiveExtractionStatus
    ? toArchiveExtractionStatus(asset.archiveExtractionStatus)
    : "pending",
});

export const toCmsProject = (cmsProject: CmsProjectFragment): CmsProject => ({
  id: cmsProject.id,
  workspaceId: cmsProject.workspaceId,
  name: cmsProject.name,
  alias: cmsProject.alias,
  description: cmsProject.description ?? undefined,
  license: cmsProject.license ?? undefined,
  readme: cmsProject.readme ?? undefined,
  visibility: cmsProject.visibility
    ? toCmsVisibility(cmsProject.visibility)
    : "public",
  createdAt: formatDate(cmsProject.createdAt),
  updatedAt: formatDate(cmsProject.updatedAt),
});

export const toCmsModel = (cmsModel: CmsModelFragment): CmsModel => ({
  id: cmsModel.id,
  projectId: cmsModel.projectId,
  name: cmsModel.name,
  description: cmsModel.description,
  key: cmsModel.key,
  editorUrl: cmsModel.editorUrl,
  publicApiEp: cmsModel.publicApiEp,
  schema: {
    schemaId: cmsModel.schema.schemaId,
    fields: cmsModel.schema.fields.map((field): CmsSchemaField => ({
      fieldId: field.fieldId,
      name: field.name,
      type: field.type ? toCmsSchemaFieldType(field.type) : "text",
      key: field.key,
      description: field.description ?? undefined,
    })),
  },
  createdAt: formatDate(cmsModel.createdAt),
  updatedAt: formatDate(cmsModel.updatedAt),
});

export const toCmsItem = (cmsItem: CmsItemFragment): CmsItem => ({
  id: cmsItem.id,
  fields: cmsItem.fields,
  createdAt: formatDate(cmsItem.createdAt),
  updatedAt: formatDate(cmsItem.updatedAt),
});

export const toCmsAsset = (cmsAsset: CmsAssetFragment): CmsAsset => ({
  id: cmsAsset.id,
  uuid: cmsAsset.uuid,
  projectId: cmsAsset.projectId,
  filename: cmsAsset.filename,
  size: cmsAsset.size,
  previewType: cmsAsset.previewType ?? undefined,
  url: cmsAsset.url,
  archiveExtractionStatus: cmsAsset.archiveExtractionStatus ?? undefined,
  public: cmsAsset.public,
  createdAt: cmsAsset.createdAt,
});

export const toWorkerConfig = (
  workerConfig: WorkerConfigFragment,
): WorkerConfig => ({
  id: workerConfig.id,
  machineType: workerConfig.machineType ?? undefined,
  computeCpuMilli: workerConfig.computeCpuMilli ?? undefined,
  computeMemoryMib: workerConfig.computeMemoryMib ?? undefined,
  bootDiskSizeGB: workerConfig.bootDiskSizeGB ?? undefined,
  taskCount: workerConfig.taskCount ?? undefined,
  maxConcurrency: workerConfig.maxConcurrency ?? undefined,
  threadPoolSize: workerConfig.threadPoolSize ?? undefined,
  channelBufferSize: workerConfig.channelBufferSize ?? undefined,
  featureFlushThreshold: workerConfig.featureFlushThreshold ?? undefined,
  nodeStatusPropagationDelayMilli:
    workerConfig.nodeStatusPropagationDelayMilli ?? undefined,
  createdAt: formatDate(workerConfig.createdAt),
  updatedAt: formatDate(workerConfig.updatedAt),
});

export const toJobStatus = (status: GraphqlJobStatus): JobStatus => {
  switch (status) {
    case "RUNNING":
      return "running";
    case "COMPLETED":
      return "completed";
    case "FAILED":
      return "failed";
    case "CANCELLED":
      return "cancelled";
    case "PENDING":
    default:
      return "queued";
  }
};

export const toIntermediateDataView = (
  view: IntermediateDataViewFragment,
): IntermediateDataView => ({
  id: view.id,
  jobId: view.jobId,
  fileId: view.fileId,
  shape: toIntermediateDataViewShape(view.shape),
  status: toIntermediateDataViewStatus(view.status),
  layers: view.layers.map((layer) => ({
    format: toIntermediateDataViewFormat(layer.format),
    entryPointUrl: layer.entryPointUrl,
    selectedFeatures: layer.selectedFeatures,
    renderedFeatures: layer.renderedFeatures,
    sizeLimitedFeatures: layer.sizeLimitedFeatures ?? undefined,
    sizeLimitedTiles: layer.sizeLimitedTiles ?? undefined,
  })),
  selectedFeatures: view.selectedFeatures ?? undefined,
  renderedFeatures: view.renderedFeatures ?? undefined,
  sizeLimitedFeatures: view.sizeLimitedFeatures ?? undefined,
  sizeLimitedTiles: view.sizeLimitedTiles ?? undefined,
  error: view.error ?? undefined,
});

const toIntermediateDataViewShape = (
  shape: GraphqlIntermediateDataViewShape,
): IntermediateDataViewShape => (shape === "GLTF" ? "gltf" : "tiles");

const toIntermediateDataViewFormat = (
  format: GraphqlIntermediateDataViewFormat,
): IntermediateDataViewFormat => {
  switch (format) {
    case "GLB":
      return "glb";
    case "CESIUM_3D_TILES":
      return "cesium3dTiles";
    case "VECTOR_TILES":
      return "vectorTiles";
  }
};

// A status this client does not know is answered as failed, so it is never
// mistaken for a view that can be opened.
const toIntermediateDataViewStatus = (
  status: GraphqlIntermediateDataViewStatus,
): IntermediateDataViewStatus => {
  switch (status) {
    case "READY":
      return "ready";
    case "EMPTY":
      return "empty";
    case "UNSUPPORTED_GEOMETRY":
      return "unsupportedGeometry";
    case "FAILED":
    default:
      return "failed";
  }
};

export const toUserFacingLogLevel = (
  level: GraphqlUserFacingLogLevel,
): UserFacingLogLevel => {
  switch (level) {
    case "ERROR":
      return UserFacingLogLevel.Error;
    case "INFO":
      return UserFacingLogLevel.Info;
    case "SUCCESS":
      return UserFacingLogLevel.Success;
    default:
      return UserFacingLogLevel.Info;
  }
};

export const toWorkflowVariable = (
  parameter: ParameterFragment,
): AnyWorkflowVariable => ({
  id: parameter.id,
  name: parameter.name,
  type: toUserParamVarType(parameter.type),
  defaultValue: parameter.defaultValue,
  required: parameter.required,
  public: parameter.public,
  config: parameter.config,
  createdAt: parameter.createdAt,
  updatedAt: parameter.updatedAt,
  projectId: parameter.projectId,
  // description: parameter.description,
});

export const toUserParamVarType = (type: ParameterType): VarType => {
  switch (type) {
    case "ARRAY":
      return "array";
    case "CHOICE":
      return "choice";
    case "COLOR":
      return "color";
    case "NUMBER":
      return "number";
    case "TEXT":
      return "text";
    case "YES_NO":
      return "yes_no";
    case "DATETIME":
      return "datetime";
    // case "GEOMETRY":
    //   return "geometry";
    // case "MESSAGE":
    //   return "message";
    // case "ATTRIBUTE_NAME":
    //   return "attribute_name";
    // case "COORDINATE_SYSTEM":
    //   return "coordinate_system";
    // case "DATABASE_CONNECTION":
    //   return "database_connection";
    // case "PASSWORD":
    //   return "password";
    // case "REPROJECTION_FILE":
    //   return "reprojection_file";
    // case "WEB_CONNECTION":
    //   return "web_connection";
    default:
      return "unsupported";
  }
};

export const toGqlParameterType = (
  type: VarType,
): ParameterType | undefined => {
  switch (type) {
    case "array":
      return "ARRAY";
    case "choice":
      return "CHOICE";
    case "color":
      return "COLOR";
    case "datetime":
      return "DATETIME";
    case "number":
      return "NUMBER";
    case "text":
      return "TEXT";
    case "yes_no":
      return "YES_NO";
    // case "coordinate_system":
    //   return ParameterType.CoordinateSystem;
    // case "attribute_name":
    //   return ParameterType.AttributeName;
    // case "database_connection":
    //   return ParameterType.DatabaseConnection;
    // case "geometry":
    //   return ParameterType.Geometry;
    // case "message":
    //   return ParameterType.Message;
    // case "password":
    //   return ParameterType.Password;
    // case "reprojection_file":
    //   return ParameterType.ReprojectionFile;
    // case "web_connection":
    //   return ParameterType.WebConnection;
    default:
      return undefined;
  }
};

// A type the server has no counterpart for is sent as text rather than
// dropped: dropping it lost the variable without any error.
export const toGqlVariableInput = (variables: Variable[]): VariableInput[] =>
  variables.map((variable) => ({
    ...variable,
    type: toGqlParameterType(variable.type) ?? "TEXT",
  }));

// The values a debug run used, sent with the run so the server records them on
// the job (it reads them back as the job's variables; the run itself takes its
// values from the workflow file). A variable with no value is left out, since
// the input's value is non-null and the server skips empty values anyway.
export const toRunParameterInputs = (
  variables: AnyWorkflowVariable[],
): RunParameterInput[] =>
  variables.flatMap((variable, index) =>
    variable.defaultValue === null || variable.defaultValue === undefined
      ? []
      : [
          {
            id: variable.id,
            name: variable.name,
            type: toGqlParameterType(variable.type) ?? "TEXT",
            required: variable.required,
            public: variable.public,
            value: variable.defaultValue,
            config: variable.config,
            index,
          },
        ],
  );

export const toArchiveExtractionStatus = (
  status: GraphqlArchiveExtractionStatus,
): ArchiveExtractionStatus => {
  switch (status) {
    case "DONE":
      return "done";
    case "FAILED":
      return "failed";
    case "IN_PROGRESS":
      return "in_progress";
    case "SKIPPED":
      return "skipped";
    case "PENDING":
    default:
      return "pending";
  }
};

export const toCmsVisibility = (
  visibility: GraphqlCmsVisibility,
): CmsVisibility => {
  switch (visibility) {
    case "PRIVATE":
      return "private";
    default:
      return "public";
  }
};

export const toCmsSchemaFieldType = (
  type: GraphQlCmsSchemaFieldType,
): CmsSchemaFieldType => {
  switch (type) {
    case "TEXTAREA":
      return "text_area";
    case "RICHTEXT":
      return "rich_text";
    case "MARKDOWNTEXT":
      return "mark_down_text";
    case "ASSET":
      return "asset";
    case "DATE":
      return "date";
    case "BOOL":
      return "bool";
    case "SELECT":
      return "select";
    case "TAG":
      return "tag";
    case "INTEGER":
      return "integer";
    case "NUMBER":
      return "number";
    case "REFERENCE":
      return "reference";
    case "CHECKBOX":
      return "checkbox";
    case "URL":
      return "url";
    case "GROUP":
      return "group";
    case "GEOMETRYOBJECT":
      return "geometry_object";
    case "GEOMETRYEDITOR":
      return "geometry_editor";
    default:
      return "text";
  }
};

export const toNamedSnapshot = (
  snapshot: NamedSnapshotFragment,
): NamedSnapshot => ({
  snapshotNumber: snapshot.snapshotNumber,
  label: snapshot.label,
  timestamp: snapshot.timestamp,
  size: snapshot.size,
  contributors: snapshot.contributors.map((c) => ({
    id: c.id,
    name: c.name,
    photoURL: c.metadata.photoURL ?? undefined,
  })),
  contributorCount: snapshot.contributorCount,
  lastEditorId: snapshot.lastEditorId ?? undefined,
});
