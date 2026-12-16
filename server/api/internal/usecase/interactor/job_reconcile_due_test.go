package interactor

import (
	"context"
	"errors"
	"sync/atomic"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/notification"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// perJobBatch reports each Batch job's status by name, and fails for names it does not know.
type perJobBatch struct {
	gateway.Batch
	status map[string]gateway.JobStatus
	// onLookup runs on each lookup, and looked records each lookup's name.
	onLookup func()
	looked   []string
}

func (b *perJobBatch) GetJobStatus(_ context.Context, name string) (gateway.JobStatus, error) {
	b.looked = append(b.looked, name)
	if b.onLookup != nil {
		b.onLookup()
	}
	s, ok := b.status[name]
	if !ok {
		return gateway.JobStatusUnknown, errors.New("batch unavailable")
	}
	return s, nil
}

// runningBatchJob is a deployment run on Batch started at startedAt.
func runningBatchJob(t *testing.T, jobs repo.Job, gcpJobID string, startedAt time.Time) *job.Job {
	t.Helper()
	running := job.StatusRunning
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).GCPJobID(gcpJobID).
		Status(job.StatusRunning).BatchStatus(&running).StartedAt(startedAt).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

// cloudRunJobStartedAt is a running debug run on Cloud Run started at startedAt.
func cloudRunJobStartedAt(t *testing.T, jobs repo.Job, startedAt time.Time) *job.Job {
	t.Helper()
	debug := true
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Debug(&debug).
		Status(job.StatusRunning).StartedAt(startedAt).MustBuild()
	require.NoError(t, jobs.Save(context.Background(), j))
	return j
}

func storedStatus(t *testing.T, jobs repo.Job, jid id.JobID) job.Status {
	t.Helper()
	j, err := jobs.FindByID(context.Background(), jid)
	require.NoError(t, err)
	return j.Status()
}

func TestJob_ReconcileDue_FinishesJobsThatEndedWithNoEvent(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	done := runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-2*time.Hour))
	busy := runningBatchJob(t, jobs, "gcp-busy", time.Now().Add(-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{
		"gcp-done": gateway.JobStatusCompleted,
		"gcp-busy": gateway.JobStatusRunning,
	}}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Unfinished: 1}, res)
	assert.Equal(t, job.StatusCompleted, storedStatus(t, jobs, done.ID()))
	assert.Equal(t, job.StatusRunning, storedStatus(t, jobs, busy.ID()))
}

func TestJob_ReconcileDue_SendsAWebhookAFinishedJobStillOwes(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := finishedTriggerJob(t, jobs, nil)
	n := &recordingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusCompleted}, n)

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 1}, res)
	assert.Equal(t, 1, n.count())
	stored, err := jobs.FindByID(context.Background(), j.ID())
	require.NoError(t, err)
	assert.NotNil(t, stored.NotifiedAt())

	res, err = i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{}, res, "a sent webhook is not due again")
	assert.Equal(t, 1, n.count())
}

func TestJob_ReconcileDue_CountsAFailureAndKeepsGoing(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	broken := runningBatchJob(t, jobs, "gcp-unknown", time.Now().Add(-2*time.Hour))
	done := runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-done": gateway.JobStatusCompleted}}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Errors: 1}, res)
	assert.Equal(t, job.StatusRunning, storedStatus(t, jobs, broken.ID()))
	assert.Equal(t, job.StatusCompleted, storedStatus(t, jobs, done.ID()))
}

func TestJob_ReconcileDue_CountsAPanicAndKeepsGoing(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	panicking := runningBatchJob(t, jobs, "gcp-panics", time.Now().Add(-2*time.Hour))
	done := runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-done": gateway.JobStatusCompleted}}
	batch.onLookup = func() {
		if batch.looked[len(batch.looked)-1] == "gcp-panics" {
			panic("lookup blew up")
		}
	}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Errors: 1}, res)
	assert.Equal(t, job.StatusRunning, storedStatus(t, jobs, panicking.ID()))
	assert.Equal(t, job.StatusCompleted, storedStatus(t, jobs, done.ID()))

	// The panic released the job's lock, so the next sweep can take it again.
	res, err = i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 1, Errors: 1}, res)
}

func TestJob_ReconcileDue_SkipsJobsStartedBeforeItsWindow(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	old := runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-reconcileDueWindow-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-done": gateway.JobStatusCompleted}}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{}, res)
	assert.Equal(t, job.StatusRunning, storedStatus(t, jobs, old.ID()))
}

func TestJob_ReconcileDue_StopsWhenItsContextEnds(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-done": gateway.JobStatusCompleted}}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})
	ctx, cancel := context.WithCancel(context.Background())
	cancel()

	res, err := i.ReconcileDue(ctx)

	assert.ErrorIs(t, err, context.Canceled)
	assert.Equal(t, interfaces.ReconcileDueResult{}, res)
}

func TestJob_ReconcileDue_ReportsACancelWithNothingDue(t *testing.T) {
	t.Parallel()
	i := newReconcileJob(memory.NewJob(), &reconcileLiveStore{}, nil, &recordingNotifier{})
	ctx, cancel := context.WithCancel(context.Background())
	cancel()

	_, err := i.ReconcileDue(ctx)

	assert.ErrorIs(t, err, context.Canceled)
}

func TestJob_ReconcileDue_ReportsACancelDuringItsLastJob(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	runningBatchJob(t, jobs, "gcp-done", time.Now().Add(-time.Hour))
	ctx, cancel := context.WithCancel(context.Background())
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-done": gateway.JobStatusCompleted}, onLookup: cancel}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	res, err := i.ReconcileDue(ctx)

	assert.ErrorIs(t, err, context.Canceled)
	assert.Equal(t, 1, res.Checked, "the counts so far come back with the error")
}

// failingSaveJobs is a job repo whose saves fail.
type failingSaveJobs struct{ repo.Job }

func (failingSaveJobs) Save(context.Context, *job.Job) error { return errors.New("db down") }
func (failingSaveJobs) SaveIfNotTerminal(context.Context, *job.Job) (bool, error) {
	return false, errors.New("db down")
}

func TestJob_Reconcile_ReportsAFailedSaveOfAnOverdueCloudRunJob(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := cloudRunJobStartedAt(t, jobs, time.Now().Add(-cloudRunResultDeadline-time.Minute))
	i := newReconcileJob(failingSaveJobs{jobs}, &reconcileLiveStore{}, nil, &recordingNotifier{})

	got, err := i.Reconcile(ctx, j.ID())

	assert.ErrorContains(t, err, "db down")
	assert.Nil(t, got, "no job claims to be failed while the row is still running")
}

func TestJob_Reconcile_FailsACloudRunJobPastItsResultDeadline(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := cloudRunJobStartedAt(t, jobs, time.Now().Add(-cloudRunResultDeadline-time.Minute))
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, &recordingNotifier{})

	got, err := i.Reconcile(ctx, j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, got.Status())
	assert.NotNil(t, got.CompletedAt())
	assert.Equal(t, job.StatusFailed, storedStatus(t, jobs, j.ID()))
}

func TestJob_Reconcile_LeavesACloudRunJobBeforeItsResultDeadline(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := cloudRunJobStartedAt(t, jobs, time.Now().Add(-cloudRunResultDeadline+time.Minute))
	i := newReconcileJob(jobs, &reconcileLiveStore{}, nil, &recordingNotifier{})

	got, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusRunning, got.Status())
	assert.Nil(t, got.CompletedAt())
}

func TestJob_Reconcile_FinishesALateCloudRunJobFromItsResult(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := cloudRunJobStartedAt(t, jobs, time.Now().Add(-cloudRunResultDeadline-time.Minute))
	live := &reconcileLiveStore{event: &gateway.JobCompleteEvent{Timestamp: time.Now(), JobID: j.ID().String(), Result: "success"}}
	i := newReconcileJob(jobs, live, nil, &recordingNotifier{})

	got, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusCompleted, got.Status())
}

func TestJob_Reconcile_LeavesALateBatchJobToBatch(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	j := runningBatchJob(t, jobs, "gcp-busy", time.Now().Add(-cloudRunResultDeadline-time.Hour))
	batch := &perJobBatch{status: map[string]gateway.JobStatus{"gcp-busy": gateway.JobStatusRunning}}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})

	got, err := i.Reconcile(context.Background(), j.ID())

	require.NoError(t, err)
	assert.Equal(t, job.StatusRunning, got.Status())
}

func TestJob_ReconcileDue_LeavesWhatItsBudgetDoesNotReachToTheNextCall(t *testing.T) {
	t.Parallel()
	jobs := memory.NewJob()
	start := time.Now()
	runningBatchJob(t, jobs, "gcp-a", start.Add(-3*time.Hour))
	runningBatchJob(t, jobs, "gcp-b", start.Add(-2*time.Hour))
	runningBatchJob(t, jobs, "gcp-c", start.Add(-time.Hour))
	clock := &dispatchClock{t: start}
	// Each Batch lookup takes most of a minute, so the budget runs out after two.
	batch := &perJobBatch{
		status: map[string]gateway.JobStatus{
			"gcp-a": gateway.JobStatusRunning,
			"gcp-b": gateway.JobStatusRunning,
			"gcp-c": gateway.JobStatusRunning,
		},
		onLookup: func() { _ = clock.sleep(context.Background(), reconcileDueBudget/2+time.Second) },
	}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, batch, &recordingNotifier{})
	i.now = clock.now

	res, err := i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Unfinished: 2, Deferred: 1}, res)
	assert.Equal(t, []string{"gcp-a", "gcp-b"}, batch.looked)

	res, err = i.ReconcileDue(context.Background())

	require.NoError(t, err)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Unfinished: 2, Deferred: 1}, res)
	assert.Equal(t, []string{"gcp-a", "gcp-b", "gcp-c", "gcp-a"}, batch.looked, "the job left over goes first, then the least recently swept")
}

// failingNotifier refuses every webhook and counts the attempts.
type failingNotifier struct {
	attempts atomic.Int32
}

func (n *failingNotifier) Send(string, notification.Payload) error {
	n.attempts.Add(1)
	return errors.New("connection refused")
}

func TestJob_Reconcile_HoldsAFailedWebhookBeforeTryingAgain(t *testing.T) {
	t.Parallel()
	ctx := context.Background()
	jobs := memory.NewJob()
	j := finishedTriggerJob(t, jobs, nil)
	n := &failingNotifier{}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusCompleted}, n)

	_, err := i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	require.EqualValues(t, 1, n.attempts.Load())

	// Past the claim lease, but well inside the hour the job has been finished.
	i.now = func() time.Time { return time.Now().Add(5 * time.Minute) }
	_, err = i.Reconcile(ctx, j.ID())
	require.NoError(t, err)
	res, err := i.ReconcileDue(ctx)
	require.NoError(t, err)

	assert.EqualValues(t, 1, n.attempts.Load(), "no retry while the webhook is held")
	assert.Equal(t, interfaces.ReconcileDueResult{}, res, "a held webhook is not due")

	// Once the hold lapses, the next sweep tries again.
	i.now = func() time.Time { return time.Now().Add(2 * time.Hour) }
	_, err = i.ReconcileDue(ctx)
	require.NoError(t, err)
	assert.EqualValues(t, 2, n.attempts.Load())
}

func TestNotificationRetryDelay_GrowsWithTheJobsAge(t *testing.T) {
	t.Parallel()
	now := time.Now()
	finishedAgo := func(d time.Duration) *job.Job {
		at := now.Add(-d)
		return job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusCompleted).
			StartedAt(at.Add(-time.Minute)).CompletedAt(&at).MustBuild()
	}

	assert.Equal(t, notificationClaimLease, notificationRetryDelay(finishedAgo(time.Second), now), "a just-finished job waits one lease")
	assert.Equal(t, time.Hour, notificationRetryDelay(finishedAgo(time.Hour), now))
	assert.Equal(t, notificationRetryMaxDelay, notificationRetryDelay(finishedAgo(3*24*time.Hour), now))
}
