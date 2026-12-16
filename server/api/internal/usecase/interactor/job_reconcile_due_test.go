package interactor

import (
	"context"
	"errors"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// perJobBatch reports each Batch job's status by name, and fails for names it does not know.
type perJobBatch struct {
	gateway.Batch
	status map[string]gateway.JobStatus
}

func (b *perJobBatch) GetJobStatus(_ context.Context, name string) (gateway.JobStatus, error) {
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
