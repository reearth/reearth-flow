package trigger

import (
	"time"

	"github.com/reearth/reearth-flow/api/pkg/variable"
)

type (
	EventSourceType string
	TimeInterval    string
)

func (t *TimeInterval) String() {
	panic("unimplemented")
}

const (
	EventSourceTypeTimeDriven EventSourceType = "TIME_DRIVEN"
	EventSourceTypeAPIDriven  EventSourceType = "API_DRIVEN"
	// EventSourceTypeCMS is run by Re:Earth CMS for its items; it has no token or schedule.
	EventSourceTypeCMS EventSourceType = "CMS"

	TimeIntervalEveryDay   TimeInterval = "EVERY_DAY"
	TimeIntervalEveryHour  TimeInterval = "EVERY_HOUR"
	TimeIntervalEveryMonth TimeInterval = "EVERY_MONTH"
	TimeIntervalEveryWeek  TimeInterval = "EVERY_WEEK"
)

type Trigger struct {
	createdAt     time.Time
	updatedAt     time.Time
	lastTriggered *time.Time
	lastRefusal   *Refusal
	createdBy     *UserID
	authTokenHash *string
	authTokenHint *string
	timeInterval  *TimeInterval
	description   string
	eventSource   EventSourceType
	variables     []variable.Variable
	id            ID
	workspaceId   WorkspaceID
	deploymentId  DeploymentID
	enabled       bool
}

func (t *Trigger) ID() ID {
	return t.id
}

func (t *Trigger) CreatedAt() time.Time {
	return t.createdAt
}

// CreatedBy is nil for triggers created before it was recorded, or by a caller
// with no user.
func (t *Trigger) CreatedBy() *UserID {
	return t.createdBy.CloneRef()
}

func (t *Trigger) UpdatedAt() time.Time {
	return t.updatedAt
}

func (t *Trigger) LastTriggered() *time.Time {
	return t.lastTriggered
}

func (t *Trigger) Workspace() WorkspaceID {
	return t.workspaceId
}

func (t *Trigger) Description() string {
	return t.description
}

func (t *Trigger) Deployment() DeploymentID {
	return t.deploymentId
}

func (t *Trigger) EventSource() EventSourceType {
	return t.eventSource
}

func (t *Trigger) TimeInterval() *TimeInterval {
	return t.timeInterval
}

func (t *Trigger) Enabled() bool {
	return t.enabled
}

func (t *Trigger) Variables() []variable.Variable {
	return t.variables
}

// LastRefusal is the latest refusal of the trigger's scheduled run that no
// started run has followed yet.
func (t *Trigger) LastRefusal() *Refusal {
	return t.lastRefusal
}

// SetLastRefusal records a refusal of the trigger's scheduled run; nil clears
// it once a run starts.
func (t *Trigger) SetLastRefusal(r *Refusal) {
	t.lastRefusal = r
}

func (t *Trigger) SetLastTriggered(lastTriggered time.Time) {
	t.lastTriggered = &lastTriggered
	t.updatedAt = time.Now()
}

func (t *Trigger) SetEventSource(eventSource EventSourceType) {
	t.eventSource = eventSource
	t.updatedAt = time.Now()
}

func (t *Trigger) SetDescription(description string) {
	t.description = description
	t.updatedAt = time.Now()
}

func (t *Trigger) SetDeployment(deploymentId DeploymentID) {
	t.deploymentId = deploymentId
	t.updatedAt = time.Now()
}

func (t *Trigger) SetTimeInterval(interval TimeInterval) {
	t.timeInterval = &interval
	t.updatedAt = time.Now()
}

func (t *Trigger) SetEnabled(enabled bool) {
	t.enabled = enabled
	t.updatedAt = time.Now()
}

func (t *Trigger) SetVariables(variables []variable.Variable) {
	t.variables = variables
	t.updatedAt = time.Now()
}

func (t *Trigger) SetUpdatedAt(updatedAt time.Time) {
	t.updatedAt = updatedAt
}
