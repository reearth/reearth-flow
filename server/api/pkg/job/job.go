package job

import (
	"time"

	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
)

type Status string

const (
	StatusPending   Status = "PENDING"
	StatusRunning   Status = "RUNNING"
	StatusCancelled Status = "CANCELLED"
	StatusCompleted Status = "COMPLETED"
	StatusFailed    Status = "FAILED"
)

// IsTerminal reports whether the status is completed, failed or cancelled.
func (s Status) IsTerminal() bool {
	return s == StatusCompleted || s == StatusFailed || s == StatusCancelled
}

// Mode discriminates how a job was dispatched. Existing run/debug jobs are
// ModeRun; the preview-schema pipeline tags its jobs ModePreviewSchema so they
// can be excluded from normal run history listings.
type Mode string

const (
	ModeRun           Mode = "run"
	ModePreviewSchema Mode = "preview-schema"
)

// ScheduledRun is one scheduled time of a time-driven trigger. A trigger has
// at most one job for each scheduled time, however often the scheduler calls.
type ScheduledRun struct {
	At      time.Time
	Trigger id.TriggerID
}

type Job struct {
	startedAt         time.Time
	completedAt       *time.Time
	notifiedAt        *time.Time
	notificationURL   *string
	failureReason     *string
	scheduledRun      *ScheduledRun
	trigger           *id.TriggerID
	origin            *Origin
	runBy             *UserID
	debug             *bool
	batchStatus       *Status
	workerStatus      *Status
	parameters        []*parameter.Parameter
	gcpJobID          string
	logsURL           string
	workerLogsURL     string
	userFacingLogsURL string
	metadataURL       string
	workflowURL       string
	status            Status
	mode              Mode
	outputURLs        []string
	deployment        *DeploymentID
	id                ID
	workspace         WorkspaceID
	projectID         *id.ProjectID
	projectVersion    *int
	artifactsPending  bool
}

func NewJob(id ID, deployment *DeploymentID, workspace WorkspaceID, gcpJobID string) *Job {
	pending := StatusPending
	return &Job{
		deployment:   deployment,
		gcpJobID:     gcpJobID,
		id:           id,
		metadataURL:  "",
		status:       StatusPending,
		batchStatus:  &pending,
		workerStatus: nil,
		startedAt:    time.Now(),
		workspace:    workspace,
	}
}

func (j *Job) ID() ID {
	return j.id
}

func (j *Job) Debug() *bool {
	return j.debug
}

func (j *Job) Deployment() *DeploymentID {
	return j.deployment
}

func (j *Job) Workspace() WorkspaceID {
	return j.workspace
}

func (j *Job) GCPJobID() string {
	return j.gcpJobID
}

func (j *Job) Status() Status {
	if j.batchStatus == nil && j.workerStatus == nil {
		return j.status // Use legacy status field
	}

	if j.workerStatus == nil && j.batchStatus != nil {
		return *j.batchStatus
	}

	if j.batchStatus == nil && j.workerStatus != nil {
		return *j.workerStatus
	}

	// Both available - apply AND logic
	if *j.batchStatus == StatusFailed || *j.workerStatus == StatusFailed {
		return StatusFailed
	}

	if *j.batchStatus == StatusCompleted && *j.workerStatus == StatusCompleted {
		return StatusCompleted
	}

	if *j.batchStatus == StatusCancelled {
		return StatusCancelled
	}

	return StatusRunning
}

func (j *Job) BatchStatus() *Status {
	return j.batchStatus
}

func (j *Job) WorkerStatus() *Status {
	return j.workerStatus
}

func (j *Job) StartedAt() time.Time {
	return j.startedAt
}

func (j *Job) CompletedAt() *time.Time {
	return j.completedAt
}

func (j *Job) LogsURL() string {
	return j.logsURL
}

func (j *Job) WorkerLogsURL() string {
	return j.workerLogsURL
}

func (j *Job) UserFacingLogsURL() string {
	return j.userFacingLogsURL
}

func (j *Job) MetadataURL() string {
	return j.metadataURL
}

// WorkflowURL is where the engine workflow the job ran is stored. It is empty
// for jobs from before it was recorded.
func (j *Job) WorkflowURL() string {
	return j.workflowURL
}

// Mode returns the dispatch mode. Existing jobs persisted before the Mode field
// existed have an empty mode and default to ModeRun.
func (j *Job) Mode() Mode {
	if j.mode == "" {
		return ModeRun
	}
	return j.mode
}

func (j *Job) OutputURLs() []string {
	return j.outputURLs
}

func (j *Job) Parameters() []*parameter.Parameter {
	return j.parameters
}

func (j *Job) ProjectID() *id.ProjectID {
	return j.projectID
}

func (j *Job) ProjectVersion() *int {
	return j.projectVersion
}

func (j *Job) SetProjectID(projectID *id.ProjectID) {
	j.projectID = projectID
}

func (j *Job) SetProjectVersion(projectVersion *int) {
	j.projectVersion = projectVersion
}

func (j *Job) SetID(id ID) {
	j.id = id
}

func (j *Job) SetDebug(debug *bool) {
	j.debug = debug
}

func (j *Job) SetDeployment(deployment *DeploymentID) {
	j.deployment = deployment
}

func (j *Job) SetWorkspace(workspace WorkspaceID) {
	j.workspace = workspace
}

// ScheduledRun is the scheduled time this job runs for, if a time-driven
// trigger started it.
func (j *Job) ScheduledRun() *ScheduledRun {
	return j.scheduledRun
}

// SetScheduledRun sets the scheduled time this job runs for. nil frees the
// time, so another job may run for it.
func (j *Job) SetScheduledRun(run *ScheduledRun) {
	j.scheduledRun = run
}

// Trigger is the trigger that started the job, if one did.
func (j *Job) Trigger() *id.TriggerID {
	return j.trigger
}

func (j *Job) SetTrigger(t *id.TriggerID) {
	j.trigger = t
}

// Origin is where outside Flow the job was started from, if it was.
func (j *Job) Origin() *Origin {
	return j.origin
}

func (j *Job) SetOrigin(o *Origin) {
	j.origin = o
}

// RunBy is the user who started the job. It is nil for runs no user started,
// such as scheduled and API trigger runs, and for jobs from before it was
// recorded.
func (j *Job) RunBy() *UserID {
	return j.runBy.CloneRef()
}

func (j *Job) SetGCPJobID(gcpJobID string) {
	j.gcpJobID = gcpJobID
}

// SetStatus sets the legacy status and stamps completedAt on finish unless already set.
func (j *Job) SetStatus(status Status) {
	j.status = status
	if (status == StatusCompleted || status == StatusFailed) && j.completedAt == nil {
		now := time.Now()
		j.completedAt = &now
	}
}

func (j *Job) SetStartedAt(startedAt time.Time) {
	j.startedAt = startedAt
}

func (j *Job) SetCompletedAt(completedAt *time.Time) {
	j.completedAt = completedAt
}

func (j *Job) SetLogsURL(logsURL string) {
	j.logsURL = logsURL
}

func (j *Job) SetWorkerLogsURL(workerLogsURL string) {
	j.workerLogsURL = workerLogsURL
}

func (j *Job) SetUserFacingLogsURL(userFacingLogsURL string) {
	j.userFacingLogsURL = userFacingLogsURL
}

func (j *Job) SetMetadataURL(metadataURL string) {
	j.metadataURL = metadataURL
}

func (j *Job) SetWorkflowURL(workflowURL string) {
	j.workflowURL = workflowURL
}

func (j *Job) SetMode(mode Mode) {
	j.mode = mode
}

func (j *Job) SetOutputURLs(outputURLs []string) {
	j.outputURLs = outputURLs
}

func (j *Job) SetBatchStatus(batchStatus Status) {
	j.batchStatus = &batchStatus
}

func (j *Job) SetWorkerStatus(workerStatus Status) {
	j.workerStatus = &workerStatus
}

func (j *Job) SetParameters(parameters []*parameter.Parameter) {
	j.parameters = parameters
}

// NotificationURL is where the job's completion webhook is sent, if anywhere.
func (j *Job) NotificationURL() *string {
	return j.notificationURL
}

func (j *Job) SetNotificationURL(url *string) {
	if url != nil && *url == "" {
		url = nil
	}
	j.notificationURL = url
}

// FailureReason says why a failed job failed, in words for its user, or nil.
func (j *Job) FailureReason() *string {
	return j.failureReason
}

func (j *Job) SetFailureReason(reason *string) {
	if reason != nil && *reason == "" {
		reason = nil
	}
	j.failureReason = reason
}

// NotifiedAt is when the completion webhook was delivered, or nil.
func (j *Job) NotifiedAt() *time.Time {
	return j.notifiedAt
}

func (j *Job) SetNotifiedAt(t *time.Time) {
	j.notifiedAt = t
}

// ArtifactsPending reports whether listing the finished job's outputs failed and must be retried.
func (j *Job) ArtifactsPending() bool {
	return j.artifactsPending
}

func (j *Job) SetArtifactsPending(pending bool) {
	j.artifactsPending = pending
}
