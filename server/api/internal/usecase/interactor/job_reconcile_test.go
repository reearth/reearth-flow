package interactor

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
	"unicode/utf8"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/notification"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	"github.com/reearth/reearthx/usecasex"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// reconcileLiveStore holds one completion event and drops it when deleted.
type reconcileLiveStore struct {
	gateway.LiveStore
	event *gateway.JobCompleteEvent
	mu    sync.Mutex
}

func (s *reconcileLiveStore) GetJobCompleteEvent(context.Context, id.JobID) (*gateway.JobCompleteEvent, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.event, nil
}

func (s *reconcileLiveStore) DeleteJobCompleteEvent(context.Context, id.JobID) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.event = nil
	return nil
}

func (s *reconcileLiveStore) hasEvent() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.event != nil
}

// reconcileBatch reports one Batch status for every job.
type reconcileBatch struct {
	gateway.Batch
	status gateway.JobStatus
	mu     sync.Mutex
}

func (b *reconcileBatch) GetJobStatus(context.Context, string) (gateway.JobStatus, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.status, nil
}

func (b *reconcileBatch) CancelJob(context.Context, string) error { return nil }

func (b *reconcileBatch) set(s gateway.JobStatus) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.status = s
}

type recordingNotifier struct {
	sent []notification.Payload
	urls []string
	mu   sync.Mutex
}

func (n *recordingNotifier) Send(url string, p notification.Payload) error {
	n.mu.Lock()
	defer n.mu.Unlock()
	n.urls = append(n.urls, url)
	n.sent = append(n.sent, p)
	return nil
}

func (n *recordingNotifier) count() int {
	n.mu.Lock()
	defer n.mu.Unlock()
	return len(n.sent)
}

// newReconcileJob is one server instance sharing the repo and live store.
func newReconcileJob(jobs repo.Job, live gateway.LiveStore, batch gateway.Batch, n notification.Notifier) *Job {
	return &Job{
		jobRepo:             jobs,
		nodeDiagnosticsRepo: &mockDiagnosticsRepo{},
		transaction:         usecasex.NewTransactor(&usecasex.NopTransaction{}, 0),
		file:                &mockCheckStatusFile{},
		batch:               batch,
		redis:               live,
		subscriptions:       subscription.NewJobManager(),
		notifier:            n,
		permissionChecker:   alwaysAllowPermissionChecker(),
		watchers:            make(map[string]struct{}),
		jobLocks:            make(map[string]*sync.Mutex),
	}
}

// runningCloudRunJob is a debug run on Cloud Run: it has no Batch job.
func runningCloudRunJob(t *testing.T, jobs repo.Job) *job.Job {
	t.Helper()
	debug := true
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Debug(&debug).
		Status(job.StatusRunning).StartedAt(time.Now().Add(-10 * time.Minute)).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

// runningTriggerJob is an API trigger run on Batch, with a webhook.
func runningTriggerJob(t *testing.T, jobs repo.Job, notificationURL string) *job.Job {
	t.Helper()
	did := id.NewDeploymentID()
	running := job.StatusRunning
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(&did).GCPJobID("gcp-1").
		Status(job.StatusRunning).BatchStatus(&running).StartedAt(time.Now().Add(-25 * time.Hour)).
		NotificationURL(&notificationURL).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

func TestJob_Reconcile_FinalizesWithTheEventTimestamp(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	url := "https://example.com/hook"
	j := runningTriggerJob(t, jobs, url)
	finishedAt := time.Now().Add(-24 * time.Hour).UTC().Truncate(time.Second)
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), Result: "success"}}
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, n)

	got, err := i.Reconcile(ctx, j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
	require.NotNil(t, got.CompletedAt())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()), "completedAt %v is the worker's finish time %v", got.CompletedAt(), finishedAt)
	assert.False(t, live.hasEvent(), "the handled event is deleted")
	require.Equal(t, 1, n.count())
	assert.Equal(t, url, n.urls[0])
	assert.Equal(t, "succeeded", n.sent[0].Status)
	assert.NotNil(t, got.NotifiedAt())
}

func TestJob_ReconcileEvent_FinalizesWithThePushedEventBeforeTheStoreHasIt(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningTriggerJob(t, jobs, "https://example.com/hook")
	finishedAt := time.Now().Add(-time.Hour).UTC().Truncate(time.Second)
	live := &reconcileLiveStore{}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, &recordingNotifier{})

	got, err := i.ReconcileEvent(ctx, &gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), Result: "success"})

	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
	require.NotNil(t, got.WorkerStatus())
	assert.Equal(t, job.StatusCompleted, *got.WorkerStatus())
	require.NotNil(t, got.CompletedAt())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()), "completedAt %v is the pushed event's finish time %v", got.CompletedAt(), finishedAt)
}

func TestJob_ReconcileEvent_PrefersTheStoredEvent(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningTriggerJob(t, jobs, "https://example.com/hook")
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "failed"}}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, &recordingNotifier{})

	got, err := i.ReconcileEvent(ctx, &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"})

	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.False(t, live.hasEvent(), "the stored event is deleted once handled")
}

func TestJob_ReconcileEvent_RefusesAnInvalidJobID(t *testing.T) {
	t.Parallel()
	i := newReconcileJob(memory.NewJob(), &reconcileLiveStore{}, &reconcileBatch{}, &recordingNotifier{})

	_, err := i.ReconcileEvent(context.Background(), &gateway.JobCompleteEvent{JobID: "not-a-uuid"})

	require.Error(t, err)
}

func TestJob_Reconcile_IsIdempotent(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	url := "https://example.com/hook"
	j := runningTriggerJob(t, jobs, url)
	finishedAt := time.Now().Add(-time.Hour).UTC().Truncate(time.Second)
	event := &gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), Result: "failed"}
	live := &reconcileLiveStore{event: event}
	n := &recordingNotifier{}
	batch := &reconcileBatch{status: gateway.JobStatusFailed}
	first := newReconcileJob(jobs, live, batch, n)
	other := newReconcileJob(jobs, live, batch, n)

	_, err := first.Reconcile(ctx, j.ID())
	require.NoError(t, err)

	// Again on the same instance.
	got, err := first.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()))

	// On another instance, even with the event still there.
	live.mu.Lock()
	live.event = event
	live.mu.Unlock()
	got, err = other.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()))

	assert.Equal(t, 1, n.count(), "the webhook is sent once")
}

func TestJob_Refresh_FinalizesACloudRunJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningCloudRunJob(t, jobs)
	finishedAt := time.Now().Add(-2 * time.Hour).UTC().Truncate(time.Second)
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), Result: "success"}}
	i := newReconcileJob(jobs, live, nil, &recordingNotifier{})

	got, err := i.Refresh(ctx, j)

	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()))
	stored, err := jobs.FindByID(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, stored.Status())
}

func TestJob_Refresh_LeavesARunningCloudRunJob(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := runningCloudRunJob(t, jobs)
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, &recordingNotifier{})

	got, err := i.Refresh(context.Background(), j)

	require.NoError(t, err)
	assert.Equal(t, job.StatusRunning, got.Status())
	assert.Nil(t, got.CompletedAt())
}

// An event that beats Batch is kept so the job still gets the worker's finish time.
func TestJob_Reconcile_KeepsTheEventUntilBatchFinishes(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).GCPJobID("gcp-1").
		Status(job.StatusPending).StartedAt(time.Now().Add(-time.Hour)).MustBuild()
	require.NoError(t, jobs.Save(ctx, j))
	finishedAt := time.Now().Add(-30 * time.Minute).UTC().Truncate(time.Second)
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), Result: "success"}}
	batch := &reconcileBatch{status: gateway.JobStatusRunning}
	i := newReconcileJob(jobs, live, batch, &recordingNotifier{})

	got, err := i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusRunning, got.Status())
	assert.True(t, live.hasEvent())

	batch.set(gateway.JobStatusCompleted)
	got, err = i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
	assert.True(t, finishedAt.Equal(*got.CompletedAt()))
	assert.False(t, live.hasEvent())
}

func TestJob_runMonitoringLoop_NotifiesAJobFinishedElsewhere(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningCloudRunJob(t, jobs)
	live := &reconcileLiveStore{}
	watcher := newReconcileJob(jobs, live, nil, &recordingNotifier{})
	watcher.monitorInterval = 10 * time.Millisecond
	ch := watcher.subscriptions.Subscribe(j.ID().String())

	// Another instance finishes the job.
	live.mu.Lock()
	live.event = &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}
	live.mu.Unlock()
	_, err := newReconcileJob(jobs, live, nil, &recordingNotifier{}).Reconcile(ctx, j.ID())
	require.NoError(t, err)

	done := make(chan struct{})
	go func() {
		watcher.runMonitoringLoop(ctx, j)
		close(done)
	}()

	select {
	case s := <-ch:
		assert.Equal(t, job.StatusCompleted, s)
	case <-time.After(5 * time.Second):
		t.Fatal("subscribers were not told the job finished")
	}
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("the loop did not stop")
	}
}

func TestJob_Subscribe_KeepsMonitoringAJobAfterAResubscribe(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningCloudRunJob(t, jobs)
	live := &reconcileLiveStore{}
	i := newReconcileJob(jobs, live, nil, &recordingNotifier{})
	i.monitorInterval = 10 * time.Millisecond

	require.NoError(t, i.StartMonitoring(ctx, j))

	first, err := i.Subscribe(ctx, j.ID())
	require.NoError(t, err)
	require.Equal(t, job.StatusRunning, <-first)
	time.Sleep(20 * i.monitorInterval)
	i.Unsubscribe(j.ID(), first)

	second, err := i.Subscribe(ctx, j.ID())
	require.NoError(t, err)
	t.Cleanup(func() { i.Unsubscribe(j.ID(), second) })
	require.Equal(t, job.StatusRunning, <-second)

	time.Sleep(20 * i.monitorInterval)
	live.mu.Lock()
	live.event = &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}
	live.mu.Unlock()

	timeout := time.After(2 * time.Second)
	var last job.Status
wait:
	for {
		select {
		case s := <-second:
			last = s
			if s == job.StatusCompleted {
				break wait
			}
		case <-timeout:
			break wait
		}
	}
	assert.Equal(t, job.StatusCompleted, last, "the subscriber is told the job finished")
	stored, err := jobs.FindByID(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, stored.Status(), "the finished job is saved")
}

// Cancelling must set the Batch status too, since Status() follows it.
func TestJob_Cancel_ABatchJobReadsCancelled(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	running := job.StatusRunning
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).GCPJobID("gcp-1").
		Status(job.StatusRunning).BatchStatus(&running).StartedAt(time.Now()).MustBuild()
	require.NoError(t, jobs.Save(ctx, j))
	i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusRunning}, &recordingNotifier{})

	got, err := i.Cancel(ctx, j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusCancelled, got.Status())
	assert.NotNil(t, got.CompletedAt())
}

// artifactsFile fails to list artifacts while err is set, and for its first failFirst calls.
type artifactsFile struct {
	*mockCheckStatusFile
	err       error
	outputs   []string
	failFirst int
	mu        sync.Mutex
}

func (f *artifactsFile) ListJobArtifacts(context.Context, string) ([]string, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.failFirst > 0 {
		f.failFirst--
		return nil, errors.New("gcs unavailable")
	}
	return f.outputs, f.err
}

func (f *artifactsFile) setErr(err error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.err = err
}

// flakyFindJobs fails the first FindByID, as a transient database error would.
type flakyFindJobs struct {
	repo.Job
	failed atomic.Bool
}

func (r *flakyFindJobs) FindByID(ctx context.Context, jid id.JobID) (*job.Job, error) {
	if r.failed.CompareAndSwap(false, true) {
		return nil, errors.New("connection reset")
	}
	return r.Job.FindByID(ctx, jid)
}

// finishedTriggerJob is a finished API trigger run whose webhook may not have been sent.
func finishedTriggerJob(t *testing.T, jobs repo.Job, notifiedAt *time.Time) *job.Job {
	t.Helper()
	did := id.NewDeploymentID()
	url := "https://example.com/hook"
	completed := job.StatusCompleted
	completedAt := time.Now().Add(-time.Hour)
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(&did).GCPJobID("gcp-1").
		Status(job.StatusCompleted).BatchStatus(&completed).WorkerStatus(&completed).
		StartedAt(completedAt.Add(-time.Hour)).CompletedAt(&completedAt).
		NotificationURL(&url).NotifiedAt(notifiedAt).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

func TestJob_Reconcile_SendsAnUnsentWebhookForAFinishedJob(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := finishedTriggerJob(t, jobs, nil)
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, n)

	got, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	assert.Equal(t, 1, n.count())
	assert.NotNil(t, got.NotifiedAt())
}

func TestJob_Reconcile_SkipsASentWebhookForAFinishedJob(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	sent := time.Now().Add(-time.Minute)
	j := finishedTriggerJob(t, jobs, &sent)
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, n)

	_, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	assert.Zero(t, n.count())
}

func TestJob_Reconcile_RetriesDiagnosticsForAFinishedJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobID := id.MustJobID(event.JobID)
	jobs := memory.NewJob()
	failed := job.StatusFailed
	completedAt := event.Timestamp
	require.NoError(t, jobs.Save(ctx, job.New().ID(jobID).Workspace(accountsid.NewWorkspaceID()).
		Status(job.StatusFailed).WorkerStatus(&failed).StartedAt(completedAt.Add(-time.Hour)).
		CompletedAt(&completedAt).MustBuild()))
	live := &reconcileLiveStore{event: &event}
	diagRepo := &mockDiagnosticsRepo{saveErr: errors.New("mongo down")}
	i := newReconcileJob(jobs, live, nil, &recordingNotifier{})
	i.nodeDiagnosticsRepo = diagRepo

	_, err := i.Reconcile(ctx, jobID)
	require.NoError(t, err)
	assert.Equal(t, 1, diagRepo.saveCalls)
	assert.True(t, live.hasEvent(), "the event is kept while diagnostics fail")

	diagRepo.saveErr = nil
	_, err = i.Reconcile(ctx, jobID)
	require.NoError(t, err)
	assert.Equal(t, 2, diagRepo.saveCalls)
	assert.False(t, live.hasEvent(), "the event is deleted once diagnostics are saved")
}

// finishedFixtureJob is the failed job the completion event fixture reports on.
func finishedFixtureJob(t *testing.T, jobs repo.Job, event gateway.JobCompleteEvent) *job.Job {
	t.Helper()
	failed := job.StatusFailed
	completedAt := event.Timestamp.Add(time.Minute)
	j := job.New().ID(id.MustJobID(event.JobID)).Workspace(accountsid.NewWorkspaceID()).
		Status(job.StatusFailed).WorkerStatus(&failed).StartedAt(completedAt.Add(-time.Hour)).
		CompletedAt(&completedAt).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

func TestJob_ReconcileEvent_SavesPushedDiagnosticsForAFinishedJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobs := memory.NewJob()
	j := finishedFixtureJob(t, jobs, event)
	completedAt := *j.CompletedAt()
	diagRepo := &mockDiagnosticsRepo{}
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, n)
	i.nodeDiagnosticsRepo = diagRepo

	got, err := i.ReconcileEvent(ctx, &event)

	require.NoError(t, err)
	assert.Equal(t, 1, diagRepo.saveCalls)
	assert.Equal(t, j.ID(), diagRepo.lastJobID)
	assert.Equal(t, job.StatusFailed, got.Status())
	require.NotNil(t, got.CompletedAt())
	assert.True(t, completedAt.Equal(*got.CompletedAt()), "the finish time is kept")
	assert.Zero(t, n.count())
}

func TestJob_ReconcileEvent_PrefersTheStoredEventForAFinishedJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobs := memory.NewJob()
	finishedFixtureJob(t, jobs, event)
	stored := event
	stored.WorkflowID = "stored-workflow"
	live := &reconcileLiveStore{event: &stored}
	diagRepo := &mockDiagnosticsRepo{}
	i := newReconcileJob(jobs, live, nil, &recordingNotifier{})
	i.nodeDiagnosticsRepo = diagRepo

	_, err := i.ReconcileEvent(ctx, &event)

	require.NoError(t, err)
	assert.Equal(t, 1, diagRepo.saveCalls)
	assert.Equal(t, "stored-workflow", diagRepo.lastWorkflowID)
	assert.False(t, live.hasEvent(), "the stored event is deleted once its diagnostics are saved")
}

func TestJob_ReconcileEvent_ReturnsAPushedDiagnosticsFailureForAFinishedJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobs := memory.NewJob()
	j := finishedFixtureJob(t, jobs, event)
	completedAt := *j.CompletedAt()
	diagRepo := &mockDiagnosticsRepo{saveErr: errors.New("db down")}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, &recordingNotifier{})
	i.nodeDiagnosticsRepo = diagRepo

	got, err := i.ReconcileEvent(ctx, &event)
	require.ErrorIs(t, err, errTerminalDiagnostics)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.True(t, completedAt.Equal(*got.CompletedAt()))

	diagRepo.saveErr = nil
	_, err = i.ReconcileEvent(ctx, &event)
	require.NoError(t, err)
	assert.Equal(t, 2, diagRepo.saveCalls)
}

func TestJob_ReconcileEvent_ReturnsAPushedDiagnosticsFailureWhenFinishing(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobs := memory.NewJob()
	did := id.NewDeploymentID()
	running := job.StatusRunning
	url := "https://example.com/hook"
	require.NoError(t, jobs.Save(ctx, job.New().ID(id.MustJobID(event.JobID)).Workspace(accountsid.NewWorkspaceID()).
		Deployment(&did).GCPJobID("gcp-1").Status(job.StatusRunning).BatchStatus(&running).
		StartedAt(event.Timestamp.Add(-time.Hour)).NotificationURL(&url).MustBuild()))
	diagRepo := &mockDiagnosticsRepo{saveErr: errors.New("db down")}
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusCompleted}, n)
	i.nodeDiagnosticsRepo = diagRepo

	got, err := i.ReconcileEvent(ctx, &event)
	require.ErrorIs(t, err, errTerminalDiagnostics)
	assert.Equal(t, job.StatusFailed, got.Status(), "the job is finished even though its diagnostics failed")

	diagRepo.saveErr = nil
	_, err = i.ReconcileEvent(ctx, &event)
	require.NoError(t, err)
	assert.Equal(t, 2, diagRepo.saveCalls)
	assert.Equal(t, 1, n.count(), "the redelivery does not finish the job again")
}

func TestJob_Reconcile_KeepsAStoredDiagnosticsFailureToItself(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	event := loadJobCompleteEventFixture(t)
	jobs := memory.NewJob()
	running := job.StatusRunning
	require.NoError(t, jobs.Save(ctx, job.New().ID(id.MustJobID(event.JobID)).Workspace(accountsid.NewWorkspaceID()).
		GCPJobID("gcp-1").Status(job.StatusRunning).BatchStatus(&running).
		StartedAt(event.Timestamp.Add(-time.Hour)).MustBuild()))
	live := &reconcileLiveStore{event: &event}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, &recordingNotifier{})
	i.nodeDiagnosticsRepo = &mockDiagnosticsRepo{saveErr: errors.New("db down")}

	got, err := i.Reconcile(ctx, id.MustJobID(event.JobID))

	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.True(t, live.hasEvent(), "the event is kept for a later retry")
}

func TestJob_Reconcile_RetriesArtifactsBeforeTheWebhook(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningTriggerJob(t, jobs, "https://example.com/hook")
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}}
	n := &recordingNotifier{}
	file := &artifactsFile{mockCheckStatusFile: &mockCheckStatusFile{}, err: errors.New("gcs unavailable"), outputs: []string{"https://example.com/out.zip"}}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, n)
	i.file = file

	got, err := i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status(), "the job finishes even when listing fails")
	assert.True(t, got.ArtifactsPending())
	assert.Zero(t, n.count(), "no webhook without outputs")

	file.setErr(nil)
	got, err = i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	assert.False(t, got.ArtifactsPending())
	assert.Equal(t, []string{"https://example.com/out.zip"}, got.OutputURLs())
	require.Equal(t, 1, n.count())
	assert.Equal(t, []string{"https://example.com/out.zip"}, n.sent[0].Outputs)
}

func TestJob_startMonitoringIfNeeded_NotifiesAFinishedJobAfterAFailedReconcile(t *testing.T) {
	t.Parallel()
	mem := memory.NewJob()
	j := runningCloudRunJob(t, mem)
	j.SetStatus(job.StatusCompleted)
	require.NoError(t, mem.Save(context.Background(), j))
	i := newReconcileJob(&flakyFindJobs{Job: mem}, &reconcileLiveStore{}, nil, &recordingNotifier{})
	ch := i.subscriptions.Subscribe(j.ID().String())

	i.startMonitoringIfNeeded(context.Background(), j.ID())

	select {
	case s := <-ch:
		assert.Equal(t, job.StatusCompleted, s)
	default:
		t.Fatal("subscribers were not told the job finished")
	}
}

func TestJob_runMonitoringLoop_RecoversArtifactsAndSendsTheWebhook(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := runningTriggerJob(t, jobs, "https://example.com/hook")
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}}
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, n)
	i.file = &artifactsFile{mockCheckStatusFile: &mockCheckStatusFile{}, failFirst: 2, outputs: []string{"https://example.com/out.zip"}}
	i.monitorInterval = 10 * time.Millisecond

	done := make(chan struct{})
	go func() {
		i.runMonitoringLoop(ctx, j)
		close(done)
	}()
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("the loop did not stop after recovering the artifacts")
	}

	got, err := jobs.FindByID(ctx, j.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
	assert.False(t, got.ArtifactsPending())
	assert.Equal(t, []string{"https://example.com/out.zip"}, got.OutputURLs())
	require.Equal(t, 1, n.count())
	assert.Equal(t, []string{"https://example.com/out.zip"}, n.sent[0].Outputs)
	assert.NotNil(t, got.NotifiedAt())
}

// deadlineFile records the deadline the webhook's log checks run under.
type deadlineFile struct {
	*mockCheckStatusFile
	deadline time.Time
	mu       sync.Mutex
}

func (f *deadlineFile) CheckJobLogExists(ctx context.Context, _ string) (bool, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.deadline, _ = ctx.Deadline()
	return false, nil
}

func TestJob_deliverNotification_FitsWithinTheClaim(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := finishedTriggerJob(t, jobs, nil)
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, n)
	file := &deadlineFile{mockCheckStatusFile: &mockCheckStatusFile{}}
	i.file = file
	start := time.Now()

	_, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	require.Equal(t, 1, n.count())
	require.False(t, file.deadline.IsZero(), "the log checks have a deadline")
	assert.WithinDuration(t, start.Add(notificationPreflightTimeout), file.deadline, 5*time.Second)
	assert.Less(t, notificationPreflightTimeout+notification.SendTimeout, notificationClaimLease)
}

func TestJob_Reconcile_RecordsAndSendsTheFailureReason(t *testing.T) {
	t.Parallel()

	t.Run("the first failed node's message", func(t *testing.T) {
		t.Parallel()
		jobs := memory.NewJob()
		j := runningTriggerJob(t, jobs, "https://example.com/hook")
		live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{
			Timestamp: time.Now(), JobID: j.ID().String(), Result: "failed",
			FailedNodes: []gateway.WireDiagnostic{
				{Code: "E0", Severity: "error", Message: "  "},
				{Code: "E1", Severity: "error", Message: "Quality check failed: 12 buildings have invalid geometry."},
				{Code: "E2", Severity: "error", Message: "A later node failed."},
			},
		}}
		n := &recordingNotifier{}
		i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusFailed}, n)

		got, err := i.Reconcile(context.Background(), j.ID())

		require.NoError(t, err)
		assert.Equal(t, job.StatusFailed, got.Status())
		want := "Quality check failed: 12 buildings have invalid geometry."
		stored, err := jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		require.NotNil(t, stored.FailureReason())
		assert.Equal(t, want, *stored.FailureReason())
		require.Equal(t, 1, n.count())
		assert.Equal(t, "failed", n.sent[0].Status)
		assert.Equal(t, want, n.sent[0].FailureReason)
	})

	t.Run("a fixed sentence when the engine reported no failed node", func(t *testing.T) {
		t.Parallel()
		jobs := memory.NewJob()
		j := runningTriggerJob(t, jobs, "https://example.com/hook")
		n := &recordingNotifier{}
		i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusFailed}, n)

		got, err := i.Reconcile(context.Background(), j.ID())

		require.NoError(t, err)
		require.NotNil(t, got.FailureReason())
		assert.Equal(t, failureReasonStopped, *got.FailureReason())
		require.Equal(t, 1, n.count())
		assert.Equal(t, failureReasonStopped, n.sent[0].FailureReason)
	})

	t.Run("none for a job that succeeded", func(t *testing.T) {
		t.Parallel()
		jobs := memory.NewJob()
		j := runningTriggerJob(t, jobs, "https://example.com/hook")
		live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}}
		n := &recordingNotifier{}
		i := newReconcileJob(jobs, live, &reconcileBatch{status: gateway.JobStatusCompleted}, n)

		got, err := i.Reconcile(context.Background(), j.ID())

		require.NoError(t, err)
		assert.Nil(t, got.FailureReason())
		require.Equal(t, 1, n.count())
		assert.Empty(t, n.sent[0].FailureReason)
	})
}

func TestFailureReasonOf(t *testing.T) {
	t.Parallel()

	t.Run("removes NUL from the message", func(t *testing.T) {
		t.Parallel()
		ev := &gateway.JobCompleteEvent{FailedNodes: []gateway.WireDiagnostic{{Message: "bad\x00 geometry"}}}

		assert.Equal(t, "bad geometry", failureReasonOf(ev))
	})

	t.Run("skips a message that is only NUL", func(t *testing.T) {
		t.Parallel()
		ev := &gateway.JobCompleteEvent{FailedNodes: []gateway.WireDiagnostic{{Message: "\x00"}, {Message: "second"}}}

		assert.Equal(t, "second", failureReasonOf(ev))
	})

	t.Run("falls back when no message is left", func(t *testing.T) {
		t.Parallel()
		ev := &gateway.JobCompleteEvent{FailedNodes: []gateway.WireDiagnostic{{Message: "\x00 "}}}

		assert.Equal(t, failureReasonStopped, failureReasonOf(ev))
	})
}

func TestTruncateFailureReason(t *testing.T) {
	t.Parallel()

	t.Run("keeps a short message", func(t *testing.T) {
		t.Parallel()

		assert.Equal(t, "bad geometry", truncateFailureReason("bad geometry"))
	})

	t.Run("cuts a long message and marks the cut", func(t *testing.T) {
		t.Parallel()

		got := truncateFailureReason(strings.Repeat("a", 5000))

		assert.Len(t, got, maxFailureReasonBytes)
		assert.True(t, strings.HasSuffix(got, "…"))
	})

	t.Run("cuts on a rune boundary", func(t *testing.T) {
		t.Parallel()

		got := truncateFailureReason("a" + strings.Repeat("建", 1000))

		assert.True(t, utf8.ValidString(got))
		assert.LessOrEqual(t, len(got), maxFailureReasonBytes)
		assert.True(t, strings.HasSuffix(got, "建…"))
	})
}

func TestJob_failCloudRunJobNow_Reason(t *testing.T) {
	t.Parallel()

	fail := func(t *testing.T, runErr error) *string {
		t.Helper()
		jobs := memory.NewJob()
		debug := true
		j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Debug(&debug).
			Status(job.StatusRunning).StartedAt(time.Now()).MustBuild()
		require.NoError(t, jobs.Save(context.Background(), j))
		i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, &recordingNotifier{})

		i.failCloudRunJobNow(context.Background(), j.ID(), runErr)

		got, err := jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		require.Equal(t, job.StatusFailed, got.Status())
		return got.FailureReason()
	}

	t.Run("a run the worker never started", func(t *testing.T) {
		t.Parallel()

		got := fail(t, fmt.Errorf("%w: pool stayed full", gateway.ErrRunNotStarted))

		require.NotNil(t, got)
		assert.Equal(t, failureReasonNotStarted, *got)
	})

	t.Run("a run that may have started", func(t *testing.T) {
		t.Parallel()

		got := fail(t, errors.New("connection reset"))

		require.NotNil(t, got)
		assert.Equal(t, failureReasonStopped, *got)
	})
}
