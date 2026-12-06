// Comprehensive GraphQL schema for Re:Earth Flow mock server
// Based on the actual schema from server/api/gql/
export const typeDefs = `
  # Scalars
  scalar Upload
  scalar Any
  scalar DateTime
  scalar URL
  scalar Lang
  scalar FileSize
  scalar JSON

  # Core interface
  interface Node {
    id: ID!
  }

  enum NodeType {
    ASSET
    PROJECT
    USER
    WORKSPACE
  }

  # Pagination
  type PageInfo {
    totalCount: Int!
    currentPage: Int
    totalPages: Int
  }

  input PageBasedPagination {
    page: Int!
    pageSize: Int!
    orderBy: String
    orderDir: OrderDirection
  }

  enum OrderDirection {
    ASC
    DESC
  }

  input Pagination {
    page: Int
    pageSize: Int
    orderBy: String
    orderDir: OrderDirection
  }

  # User Types
  type User implements Node {
    email: String!
    host: String
    id: ID!
    name: String!
    metadata: UserMetadata!
  }

  type Me {
    auths: [String!]!
    email: String!
    id: ID!
    lang: Lang!
    metadata: UserMetadata!
    myWorkspace: Workspace
    myWorkspaceId: ID!
    name: String!
    workspaces: [Workspace!]!
  }

  enum Theme {
    DEFAULT
    LIGHT
    DARK
  }

  type UserMetadata {
    description: String
    website: String
    photoURL: String
    theme: Theme!
    lang: Lang!
  }

  # Workspace Types
  type Workspace implements Node {
    assets(pagination: Pagination): AssetConnection!
    id: ID!
    members: [WorkspaceMember!]!
    metadata: WorkspaceMetadata!
    name: String!
    personal: Boolean!
    projects(
      includeArchived: Boolean
      pagination: Pagination
    ): ProjectConnection!
  }

  type WorkspaceMetadata {
    photoURL: String
  }

  type WorkspaceMember {
    role: Role!
    user: User
    userId: ID!
  }

  enum Role {
    maintainer
    owner
    reader
    writer
  }

  # Parameter Types
  type Parameter {
    createdAt: DateTime!
    id: ID!
    index: Int!
    name: String!
    projectId: ID!
    required: Boolean!
    public: Boolean!
    type: ParameterType!
    updatedAt: DateTime!
    defaultValue: Any
    config: JSON
  }

  enum ParameterType {
    CHOICE
    COLOR
    DATETIME
    FILE_FOLDER
    MESSAGE
    NUMBER
    PASSWORD
    TEXT
    YES_NO
    ATTRIBUTE_NAME
    COORDINATE_SYSTEM
    DATABASE_CONNECTION
    GEOMETRY
    REPROJECTION_FILE
    WEB_CONNECTION
  }

  # Project Types
  type Project implements Node {
    basicAuthPassword: String!
    basicAuthUsername: String!
    createdAt: DateTime!
    createdById: ID
    description: String!
    deployment: Deployment
    id: ID!
    isArchived: Boolean!
    isBasicAuthActive: Boolean!
    name: String!
    parameters: [Parameter!]!
    updatedAt: DateTime!
    updatedById: ID
    sharedToken: String
    version: Int!
    workspace: Workspace
    workspaceId: ID!
    isLocked: Boolean
    alias: String!
    visibility: ProjectVisibility!
    readme: String!
    license: String!
    topics: [String!]!
    starCount: Int!
    starred: Boolean!
  }

  enum ProjectVisibility {
    PUBLIC
    PRIVATE
  }

  type ProjectAliasAvailability {
    alias: String!
    available: Boolean!
  }

  type WorkspacePolicy {
    workspaceId: ID!
    canCreatePrivateProject: Boolean!
    canScheduleHourly: Boolean!
  }

  # Asset Types

  enum ArchiveExtractionStatus {
    SKIPPED
    PENDING
    IN_PROGRESS
    DONE
    FAILED
  }

  type Asset implements Node {
    id: ID!
    workspaceId: ID!
    createdAt: DateTime!
    fileName: String!
    size: FileSize!
    contentType: String!
    name: String!
    url: String!
    uuid: String!
    flatFiles: Boolean!
    public: Boolean!
    archiveExtractionStatus: ArchiveExtractionStatus
    Workspace: Workspace
  }

  enum AssetSortType {
    DATE
    NAME
    SIZE
  }

  # Deployment Types
  type Deployment implements Node {
    createdAt: DateTime!
    description: String!
    headId: ID
    isHead: Boolean!
    id: ID!
    parameters: [Parameter!]!
    project: Project
    projectId: ID
    updatedAt: DateTime!
    version: String!
    workflowUrl: String!
    workspace: Workspace
    workspaceId: ID!
  }

  # Diagnostic Types
  # category/severity/effectiveDisposition are plain strings, not enums, so an
  # engine value this build has never seen still round trips.
  type Diagnostic {
    code: String!
    category: String!
    severity: String!
    effectiveDisposition: String
    nodeId: String
    actionType: String
    featureId: ID
    message: String!
    help: String
    aggregatedCount: Int
    sampleFeatureIds: [ID!]
  }

  # Job Types
  type Job implements Node {
    completedAt: DateTime
    deployment: Deployment
    deploymentId: ID!
    debug: Boolean
    id: ID!
    workerLogsURL: String
    userFacingLogsURL: String
    outputURLs: [String!]
    startedAt: DateTime!
    status: JobStatus!
    workspace: Workspace
    workspaceId: ID!
    logs(since: DateTime!): [Log]
    failedNodes: [Diagnostic!]
    droppedEventCount: Int
    nodeDiagnostics(nodeId: String!): [Diagnostic!]
    workflow: JSON
    variables: [Variable!]!
    triggerId: ID
    trigger: Trigger
    runById: ID
  }

  type Variable {
    key: String!
    type: ParameterType!
    value: Any!
  }

  input VariableInput {
    key: String!
    type: ParameterType!
    value: Any!
  }

  enum JobStatus {
    CANCELLED
    COMPLETED
    FAILED
    PENDING
    RUNNING
  }

  # Log Types
  enum LogLevel {
    ERROR
    WARN
    INFO
    DEBUG
    TRACE
  }

  type Log {
    jobId: ID!
    nodeId: ID
    timestamp: DateTime!
    logLevel: LogLevel!
    message: String!
  }

  # Document Types
  type ProjectDocument {
    id: ID!
    projectId: ID!
    content: JSON!
    createdAt: DateTime!
    updatedAt: DateTime!
  }

  type ProjectSnapshot {
    id: ID!
    projectId: ID!
    content: JSON!
    createdAt: DateTime!
    metadata: ProjectSnapshotMetadata!
  }

  type ProjectSnapshotMetadata {
    id: ID!
    version: String!
    description: String
    createdAt: DateTime!
  }

  type NamedSnapshotState {
    snapshotNumber: Int!
    updates: [Int!]!
  }

  type NamedSnapshot {
    snapshotNumber: Int!
    label: String!
    timestamp: DateTime!
    size: Int!
    contributorIds: [ID!]!
    contributors: [User!]!
    contributorCount: Int!
    lastEditorId: ID
    lastEditor: User
  }

  # Trigger Types
  type Trigger implements Node {
    id: ID!
    workspaceId: ID!
    projectId: ID!
    name: String!
    enabled: Boolean!
    schedule: String
    webhook: String
    createdAt: DateTime!
    updatedAt: DateTime!
  }

  # Sharing Types
  type ProjectSharingInfoPayload {
    projectId: ID!
    enabled: Boolean!
    token: String
  }

  type SharedProjectPayload {
    project: Project!
    sharedToken: String!
  }

  # CMS Types

  type CMSProject {
    id: ID!
    name: String!
    alias: String!
    description: String
    license: String
    readme: String
    workspaceId: ID!
    visibility: CMSVisibility!
    createdAt: DateTime!
    updatedAt: DateTime!
  }

  enum CMSVisibility {
    PUBLIC
    PRIVATE
  }

  type CMSModel {
    id: ID!
    projectId: ID!
    name: String!
    description: String!
    key: String!
    schema: CMSSchema!
    publicApiEp: String!
    editorUrl: String!
    createdAt: DateTime!
    updatedAt: DateTime!
  }
  type CMSSchema {
    schemaId: ID!
    fields: [CMSSchemaField!]!
  }

  type CMSSchemaField {
    fieldId: ID!
    name: String!
    type: CMSSchemaFieldType!
    key: String!
    description: String!
  }

  enum CMSSchemaFieldType {
    TEXT
    TEXTAREA
    RICHTEXT
    MARKDOWNTEXT
    ASSET
    DATE
    BOOL
    SELECT
    TAG
    INTEGER
    NUMBER
    REFERENCE
    CHECKBOX
    URL
    GROUP
    GEOMETRYOBJECT
    GEOMETRYEDITOR
  }

  type CMSItem {
    id: ID!
    fields: JSON!
    createdAt: DateTime!
    updatedAt: DateTime!
  }

  type CMSAsset {
    id: ID!
    uuid: String!
    projectId: ID!
    filename: String!
    size: Int!
    previewType: String
    url: String!
    archiveExtractionStatus: String
    public: Boolean!
    createdAt: DateTime!
  }

  # Connection Types
  type AssetConnection {
    nodes: [Asset]!
    pageInfo: PageInfo!
    totalCount: Int!
  }

  type ProjectConnection {
    nodes: [Project]!
    pageInfo: PageInfo!
    totalCount: Int!
  }

  type JobConnection {
    nodes: [Job]!
    pageInfo: PageInfo!
    totalCount: Int!
  }

  type DeploymentConnection {
    nodes: [Deployment]!
    pageInfo: PageInfo!
    totalCount: Int!
  }

  type TriggerConnection {
    nodes: [Trigger]!
    pageInfo: PageInfo!
    totalCount: Int!
  }

  type CMSModelsConnection {
    models: [CMSModel!]!
    totalCount: Int!
  }

  type CMSItemsConnection {
    items: [CMSItem!]!
    totalCount: Int!
  }

  type CMSPageInfo {
    page: Int!
    pageSize: Int!
  }

  type CMSAssetsConnection {
    assets: [CMSAsset!]!
    totalCount: Int!
    pageInfo: CMSPageInfo!
  }

  # Input Types - User
  input SignupInput {
    userId: ID
    lang: Lang
    workspaceId: ID
    secret: String
  }

  input UpdateMeInput {
    name: String
    email: String
    password: String
    passwordConfirmation: String
    lang: Lang
  }

  input RemoveMyAuthInput {
    auth: String!
  }

  input DeleteMeInput {
    userId: ID!
  }

  # Input Types - Workspace
  input CreateWorkspaceInput {
    name: String!
  }

  input UpdateWorkspaceInput {
    workspaceId: ID!
    name: String!
  }

  input AddMemberToWorkspaceInput {
    workspaceId: ID!
    userId: ID!
    role: Role!
  }

  input RemoveMemberFromWorkspaceInput {
    workspaceId: ID!
    userId: ID!
  }

  input UpdateMemberOfWorkspaceInput {
    workspaceId: ID!
    userId: ID!
    role: Role!
  }

  input DeleteWorkspaceInput {
    workspaceId: ID!
  }

  # Input Types - Project
  input CreateProjectInput {
    workspaceId: ID!
    name: String
    description: String
    archived: Boolean
    alias: String
    visibility: ProjectVisibility
    readme: String
    license: String
    topics: [String!]
  }

  input UpdateProjectInput {
    projectId: ID!
    name: String
    description: String
    archived: Boolean
    isBasicAuthActive: Boolean
    basicAuthUsername: String
    basicAuthPassword: String
    alias: String
    visibility: ProjectVisibility
    readme: String
    license: String
    topics: [String!]
  }

  input SetProjectStarInput {
    projectId: ID!
    starred: Boolean!
  }

  input DeleteProjectInput {
    projectId: ID!
  }

  input RunParameterInput {
    id: ID!
    name: String!
    type: ParameterType!
    required: Boolean!
    public: Boolean!
    value: Any!
    config: JSON
    index: Int!
  }

  input RunProjectInput {
    projectId: ID!
    workspaceId: ID!
    file: Upload!
    previousJobId: ID
    startNodeId: ID
    parameters: [RunParameterInput!]
  }

  input PreviewSchemaInput {
    projectId: ID!
    workspaceId: ID!
    file: Upload!
    sampleSize: Int
  }

  type PreviewSchemaPayload {
    job: Job!
  }

  # Input Types - Parameter
  input DeclareParameterInput {
    name: String!
    type: ParameterType!
    required: Boolean!
    value: Any
    index: Int
  }

  input UpdateParameterValueInput {
    value: Any!
  }

  input UpdateParameterOrderInput {
    paramId: ID!
    newIndex: Int!
  }

  input RemoveParameterInput {
    paramId: ID!
  }

  # Input Types - Deployment
  input CreateDeploymentInput {
    workspaceId: ID!
    file: Upload!
    projectId: ID
    description: String!
  }

  input DeleteDeploymentInput {
    deploymentId: ID!
  }

  input ExecuteDeploymentInput {
    deploymentId: ID!
    variables: [VariableInput!]
  }

  input GetHeadInput {
    workspaceId: ID!
    projectId: ID
  }

  input GetByVersionInput {
    workspaceId: ID!
    projectId: ID
    version: String!
  }

  input UpdateDeploymentInput {
    deploymentId: ID!
    file: Upload
    description: String
  }

  # Input Types - Job
  input CancelJobInput {
    jobId: ID!
  }

  # Input Types - Asset
  input CreateAssetInput {
    workspaceId: ID!
    file: Upload!
    name: String
  }

  input UpdateAssetInput {
    assetId: ID!
    name: String
  }

  input DeleteAssetInput {
    assetId: ID!
  }

  # Payload Types - User
  type UpdateMePayload {
    me: Me!
  }

  type SignupPayload {
    user: User!
    workspace: Workspace!
  }

  type DeleteMePayload {
    userId: ID!
  }

  # Payload Types - Workspace
  type CreateWorkspacePayload {
    workspace: Workspace!
  }

  type UpdateWorkspacePayload {
    workspace: Workspace!
  }

  type AddMemberToWorkspacePayload {
    workspace: Workspace!
  }

  type RemoveMemberFromWorkspacePayload {
    workspace: Workspace!
  }

  type UpdateMemberOfWorkspacePayload {
    workspace: Workspace!
  }

  type DeleteWorkspacePayload {
    workspaceId: ID!
  }

  # Payload Types - Project
  type ProjectPayload {
    project: Project!
  }

  type DeleteProjectPayload {
    projectId: ID!
  }

  type RunProjectPayload {
    job: Job!
  }

  # Payload Types - Deployment
  type DeploymentPayload {
    deployment: Deployment!
  }

  type DeleteDeploymentPayload {
    deploymentId: ID!
  }

  type JobPayload {
    job: Job!
  }

  # Payload Types - Job
  type CancelJobPayload {
    job: Job
  }

  # Payload Types - Asset

  type CreateAssetPayload {
    asset: Asset!
  }

  type UpdateAssetPayload {
    asset: Asset!
  }

  type DeleteAssetPayload {
    assetId: ID!
  }

  # Root Types
  type Query {
    # Core queries
    node(id: ID!, type: NodeType!): Node
    nodes(id: [ID!]!, type: NodeType!): [Node]!

    # User queries
    me: Me
    searchUser(nameOrEmail: String!): User

    # Workspace queries - implicit through Me.workspaces

    # Project queries
    projects(
      workspaceId: ID!
      includeArchived: Boolean
      keyword: String
      createdBy: [ID!]
      pagination: PageBasedPagination!
    ): ProjectConnection!
    checkProjectAlias(workspaceId: ID!, alias: String!, projectId: ID): ProjectAliasAvailability!
    workspacePolicy(workspaceId: ID!): WorkspacePolicy!
    projectSharingInfo(projectId: ID!): ProjectSharingInfoPayload!
    sharedProject(token: String!): SharedProjectPayload!

    # Asset queries
    assets(
      workspaceId: ID!
      pagination: PageBasedPagination!
      keyword: String
      sort: AssetSortType
    ): AssetConnection!

    # Deployment queries
    deployments(workspaceId: ID!, pagination: PageBasedPagination!): DeploymentConnection!
    deploymentByVersion(input: GetByVersionInput!): Deployment
    deploymentHead(input: GetHeadInput!): Deployment
    deploymentVersions(workspaceId: ID!, projectId: ID): [Deployment!]!

    # Job queries
    jobs(workspaceId: ID!, pagination: PageBasedPagination!): JobConnection!
    job(id: ID!): Job
    recentDebugRuns(projectId: ID!): [Job!]!

    # Node execution queries

    # Document queries
    latestProjectSnapshot(projectId: ID!): ProjectDocument
    projectSnapshot(projectId: ID!, version: String!): ProjectSnapshot!
    projectHistory(projectId: ID!, pagination: PageBasedPagination!): [ProjectSnapshotMetadata!]!
    projectNamedSnapshots(projectId: ID!): [NamedSnapshot!]!
    projectNamedSnapshot(projectId: ID!, snapshotNumber: Int!): NamedSnapshotState!

    # Trigger queries
    triggers(workspaceId: ID!, pagination: PageBasedPagination!): TriggerConnection!

    # CMS queries
    cmsProject(workspaceId: ID!, projectIdOrAlias: ID!): CMSProject
    cmsProjects(workspaceIds: [ID!]!, publicOnly: Boolean, page: Int, pageSize: Int): [CMSProject!]!
    cmsModels(workspaceId: ID!, projectId: ID!, page: Int, pageSize: Int): [CMSModelsConnection!]!
    cmsItems(workspaceId: ID!, projectId: ID!, modelId: ID!, keyword: String, page: Int, pageSize: Int): CMSItemsConnection!
    cmsAsset(workspaceId: ID!, assetId: ID!): CMSAsset
    cmsAssets(workspaceId: ID!, projectId: ID!, page: Int, pageSize: Int): CMSAssetsConnection!
    cmsModelExportUrl(workspaceId: ID!, projectId: ID!, modelId: ID!): String!
  }

  type Mutation {
    # User mutations
    signup(input: SignupInput!): SignupPayload
    updateMe(input: UpdateMeInput!): UpdateMePayload
    removeMyAuth(input: RemoveMyAuthInput!): UpdateMePayload
    deleteMe(input: DeleteMeInput!): DeleteMePayload

    # Workspace mutations
    createWorkspace(input: CreateWorkspaceInput!): CreateWorkspacePayload
    deleteWorkspace(input: DeleteWorkspaceInput!): DeleteWorkspacePayload
    updateWorkspace(input: UpdateWorkspaceInput!): UpdateWorkspacePayload
    addMemberToWorkspace(input: AddMemberToWorkspaceInput!): AddMemberToWorkspacePayload
    removeMemberFromWorkspace(input: RemoveMemberFromWorkspaceInput!): RemoveMemberFromWorkspacePayload
    updateMemberOfWorkspace(input: UpdateMemberOfWorkspaceInput!): UpdateMemberOfWorkspacePayload

    # Project mutations
    createProject(input: CreateProjectInput!): ProjectPayload
    updateProject(input: UpdateProjectInput!): ProjectPayload
    deleteProject(input: DeleteProjectInput!): DeleteProjectPayload
    setProjectStar(input: SetProjectStarInput!): ProjectPayload
    runProject(input: RunProjectInput!): RunProjectPayload
    previewSchema(input: PreviewSchemaInput!): PreviewSchemaPayload!

    # Document / version-history mutations
    saveNamedSnapshot(projectId: ID!, label: String!): NamedSnapshot!

    # Parameter mutations
    declareParameter(projectId: ID!, input: DeclareParameterInput!): Parameter!
    updateParameterValue(paramId: ID!, input: UpdateParameterValueInput!): Parameter!
    updateParameterOrder(projectId: ID!, input: UpdateParameterOrderInput!): [Parameter!]!
    removeParameter(input: RemoveParameterInput!): Boolean!

    # Asset mutations
    createAsset(input: CreateAssetInput!): CreateAssetPayload
    updateAsset(input: UpdateAssetInput!): UpdateAssetPayload
    deleteAsset(input: DeleteAssetInput!): DeleteAssetPayload

    # Deployment mutations
    createDeployment(input: CreateDeploymentInput!): DeploymentPayload
    updateDeployment(input: UpdateDeploymentInput!): DeploymentPayload
    deleteDeployment(input: DeleteDeploymentInput!): DeleteDeploymentPayload
    executeDeployment(input: ExecuteDeploymentInput!): JobPayload

    # Job mutations
    cancelJob(input: CancelJobInput!): CancelJobPayload!
  }

  type Subscription {
    # Job subscriptions
    jobStatus(jobId: ID!): JobStatus!

    # Log subscriptions
    logs(jobId: ID!): Log
  }

  schema {
    query: Query
    mutation: Mutation
    subscription: Subscription
  }
`;
