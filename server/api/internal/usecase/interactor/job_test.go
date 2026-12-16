package interactor

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/url"
	"os"
	"sync"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/asset"
	"github.com/reearth/reearth-flow/api/pkg/diagnostic"
	"github.com/reearth/reearth-flow/api/pkg/file"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	pkglog "github.com/reearth/reearth-flow/api/pkg/log"
	"github.com/reearth/reearth-flow/api/pkg/notification"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
	"github.com/reearth/reearthx/rerror"
	"github.com/reearth/reearthx/usecasex"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// Shared fixture, also read by the gateway tests and the subscriber module.
const jobCompleteDiagnosticsFixturePath = "../../../../testdata/diagnostics/job_complete_with_diagnostics.json"

func loadJobCompleteEventFixture(t *testing.T) gateway.JobCompleteEvent {
	t.Helper()
	raw, err := os.ReadFile(jobCompleteDiagnosticsFixturePath)
	require.NoError(t, err)
	var event gateway.JobCompleteEvent
	require.NoError(t, json.Unmarshal(raw, &event))
	return event
}

type mockCheckStatusRedis struct {
	event       *gateway.JobCompleteEvent
	logs        []*pkglog.Log
	logsErr     error
	deleteErr   error
	deleteCalls int
	logsCalls   int
}

func (m *mockCheckStatusRedis) GetLogs(ctx context.Context, since, until time.Time, jobID id.JobID) ([]*pkglog.Log, error) {
	m.logsCalls++
	return m.logs, m.logsErr
}

func (m *mockCheckStatusRedis) GetUserFacingLogs(ctx context.Context, since, until time.Time, jobID id.JobID) ([]*userfacinglog.UserFacingLog, error) {
	return nil, nil
}

func (m *mockCheckStatusRedis) GetJobCompleteEvent(ctx context.Context, jobID id.JobID) (*gateway.JobCompleteEvent, error) {
	return m.event, nil
}

func (m *mockCheckStatusRedis) DeleteJobCompleteEvent(ctx context.Context, jobID id.JobID) error {
	m.deleteCalls++
	return m.deleteErr
}

func (m *mockCheckStatusRedis) GetNodeDiagnostics(ctx context.Context, jobID id.JobID, nodeID string) ([]*diagnostic.Diagnostic, error) {
	return nil, nil
}

func (m *mockCheckStatusRedis) GetJobDiagnostics(ctx context.Context, jobID id.JobID) ([]*diagnostic.Diagnostic, error) {
	return nil, nil
}

// The shared mockJobRepo panics on Save; these tests need it to work.
type mockCheckStatusJobRepo struct {
	job *job.Job
	// stored is the status at the last save, as a database column holds it.
	stored    job.Status
	saveCalls int
}

func (m *mockCheckStatusJobRepo) FindByID(ctx context.Context, jobID id.JobID) (*job.Job, error) {
	return m.job, nil
}

func (m *mockCheckStatusJobRepo) FindByIDs(ctx context.Context, jobIDs id.JobIDList) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockCheckStatusJobRepo) FindByWorkspace(ctx context.Context, workspaceID accountsid.WorkspaceID, p *interfaces.PaginationParam, keyword *string) ([]*job.Job, *interfaces.PageBasedInfo, error) {
	return nil, nil, nil
}

func (m *mockCheckStatusJobRepo) FindByProject(ctx context.Context, projectID id.ProjectID) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockCheckStatusJobRepo) FindRecentDebugByProject(ctx context.Context, projectID id.ProjectID, limit int) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockCheckStatusJobRepo) Save(ctx context.Context, j *job.Job) error {
	m.saveCalls++
	m.job = j
	m.stored = j.Status()
	return nil
}

func (m *mockCheckStatusJobRepo) ClaimNotification(context.Context, id.JobID, time.Time, time.Time) (bool, error) {
	return true, nil
}

func (m *mockCheckStatusJobRepo) MarkNotified(_ context.Context, _ id.JobID, at time.Time) error {
	m.job.SetNotifiedAt(&at)
	return nil
}

func (m *mockCheckStatusJobRepo) MarkSwept(context.Context, id.JobID, time.Time) error {
	panic("unimplemented")
}

func (m *mockCheckStatusJobRepo) DeferNotification(context.Context, id.JobID, time.Time) error {
	panic("unimplemented")
}

func (m *mockCheckStatusJobRepo) FindIDsToReconcile(context.Context, time.Time, time.Time, int) (id.JobIDList, error) {
	panic("unimplemented")
}

func (m *mockCheckStatusJobRepo) SaveIfNotTerminal(ctx context.Context, j *job.Job) (bool, error) {
	if m.stored.IsTerminal() {
		return false, nil
	}
	return true, m.Save(ctx, j)
}

func (m *mockCheckStatusJobRepo) Filtered(filter repo.WorkspaceFilter) repo.Job {
	return m
}

func (m *mockCheckStatusJobRepo) Remove(ctx context.Context, jobID id.JobID) error {
	return nil
}

func (m *mockCheckStatusJobRepo) CountRunningByWorkspace(context.Context, accountsid.WorkspaceID, time.Time) (int, error) {
	return 0, nil
}

func (m *mockCheckStatusJobRepo) FindRunningByWorkspace(context.Context, accountsid.WorkspaceID, time.Time) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockCheckStatusJobRepo) FindByScheduledRun(_ context.Context, _ job.ScheduledRun) (*job.Job, error) {
	return nil, rerror.ErrNotFound
}

func (m *mockCheckStatusJobRepo) SaveIfRunningBelow(ctx context.Context, j *job.Job, _ int, _ time.Time) error {
	return m.Save(ctx, j)
}

func (m *mockCheckStatusJobRepo) RemoveByProject(ctx context.Context, projectID id.ProjectID) error {
	return nil
}

type mockCheckStatusFile struct{}

func (m *mockCheckStatusFile) ReadAsset(context.Context, string) (io.ReadCloser, int64, error) {
	return nil, 0, nil
}
func (m *mockCheckStatusFile) ReadActions(context.Context, string) (io.ReadCloser, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) UploadAsset(context.Context, *file.File) (*url.URL, int64, error) {
	return nil, 0, nil
}
func (m *mockCheckStatusFile) DeleteAsset(context.Context, *url.URL) error { return nil }
func (m *mockCheckStatusFile) ReadWorkflow(context.Context, string) (io.ReadCloser, int64, error) {
	return nil, 0, nil
}
func (m *mockCheckStatusFile) UploadWorkflow(context.Context, *file.File) (*url.URL, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) RemoveWorkflow(context.Context, *url.URL) error { return nil }
func (m *mockCheckStatusFile) ReadMetadata(context.Context, string) (io.ReadCloser, int64, error) {
	return nil, 0, nil
}
func (m *mockCheckStatusFile) UploadMetadata(context.Context, string, []string) (*url.URL, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) RemoveMetadata(context.Context, *url.URL) error { return nil }
func (m *mockCheckStatusFile) ReadArtifact(context.Context, string) (io.ReadCloser, int64, error) {
	return nil, 0, nil
}
func (m *mockCheckStatusFile) ListJobArtifacts(context.Context, string) ([]string, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) GetJobLogURL(string) string { return "" }
func (m *mockCheckStatusFile) CheckJobLogExists(context.Context, string) (bool, error) {
	return false, nil
}
func (m *mockCheckStatusFile) GetJobWorkerLogURL(string) string { return "" }
func (m *mockCheckStatusFile) CheckJobWorkerLogExists(context.Context, string) (bool, error) {
	return false, nil
}
func (m *mockCheckStatusFile) GetJobUserFacingLogURL(string) string { return "" }
func (m *mockCheckStatusFile) CheckJobUserFacingLogExists(context.Context, string) (bool, error) {
	return false, nil
}
func (m *mockCheckStatusFile) GetJobPreviewSchemaURL(string) string       { return "" }
func (m *mockCheckStatusFile) GetJobPreviewSchemaUploadURI(string) string { return "" }
func (m *mockCheckStatusFile) CheckJobPreviewSchemaExists(context.Context, string) (bool, error) {
	return false, nil
}
func (m *mockCheckStatusFile) GetIntermediateDataURL(context.Context, string, string) string {
	return ""
}
func (m *mockCheckStatusFile) CheckIntermediateDataExists(context.Context, string, string) (bool, error) {
	return false, nil
}
func (m *mockCheckStatusFile) IssueUploadAssetLink(context.Context, gateway.IssueUploadAssetParam) (*gateway.UploadAssetLink, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) GetPublicAssetURL(string, string) (*url.URL, error) { return nil, nil }
func (m *mockCheckStatusFile) UploadedAsset(context.Context, *asset.Upload) (*file.File, error) {
	return nil, nil
}
func (m *mockCheckStatusFile) WriteCancelFlag(ctx context.Context, jobID string) error { return nil }
func (m *mockCheckStatusFile) CancelFlagURI(jobID string) string                       { return "" }

// Leaves GCPJobID empty, which skips Batch polling.
func newCheckStatusJob(jobRepo *mockCheckStatusJobRepo, diagRepo repo.NodeDiagnostics, redisMock *mockCheckStatusRedis) *Job {
	return &Job{
		jobRepo:             jobRepo,
		nodeDiagnosticsRepo: diagRepo,
		transaction:         usecasex.NewTransactor(&usecasex.NopTransaction{}, 0),
		file:                &mockCheckStatusFile{},
		redis:               redisMock,
		subscriptions:       subscription.NewJobManager(),
		notifier:            notification.NewHTTPNotifier(),
		permissionChecker:   alwaysAllowPermissionChecker(),
		watchers:            make(map[string]struct{}),
		jobLocks:            make(map[string]*sync.Mutex),
	}
}

type mockCloudRunWorker struct {
	runJob    func(ctx context.Context, p gateway.RunJobParam) (gateway.JobStatus, error)
	cancelled chan id.JobID
}

func (m *mockCloudRunWorker) RunJob(ctx context.Context, p gateway.RunJobParam) (gateway.JobStatus, error) {
	return m.runJob(ctx, p)
}

func (m *mockCloudRunWorker) PreviewSchema(ctx context.Context, p gateway.ProbeSchemaParam) (gateway.JobStatus, error) {
	return gateway.JobStatusCompleted, nil
}

func (m *mockCloudRunWorker) CancelJob(ctx context.Context, jobID id.JobID) error {
	if m.cancelled != nil {
		m.cancelled <- jobID
	}
	return nil
}
func (m *mockCloudRunWorker) EngineVersion(context.Context) (string, error) { return "", nil }

func TestJob_RunCloudRunWorker_CancelsARunPastItsLimit(t *testing.T) {
	t.Parallel()

	pending, err := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusPending).StartedAt(time.Now()).Build()
	require.NoError(t, err)

	jobRepo := &mockCheckStatusJobRepo{job: pending}
	i := newCheckStatusJob(jobRepo, &mockDiagnosticsRepo{}, &mockCheckStatusRedis{})
	worker := &mockCloudRunWorker{
		cancelled: make(chan id.JobID, 1),
		runJob: func(ctx context.Context, p gateway.RunJobParam) (gateway.JobStatus, error) {
			<-ctx.Done()
			return gateway.JobStatusFailed, ctx.Err()
		},
	}
	i.cloudRunWorker = worker

	i.RunCloudRunWorker(pending, gateway.RunJobParam{JobID: pending.ID(), MaxRunDuration: 10 * time.Millisecond}, nil)

	select {
	case got := <-worker.cancelled:
		assert.Equal(t, pending.ID(), got)
	case <-time.After(5 * time.Second):
		t.Fatal("the run was not cancelled after its limit")
	}
}

func TestJob_Reconcile_TerminalDiagnosticsMerge(t *testing.T) {
	event := loadJobCompleteEventFixture(t)
	jobID := id.MustJobID(event.JobID)
	testJob := job.NewJob(jobID, nil, accountsid.NewWorkspaceID(), "")

	jobRepo := &mockCheckStatusJobRepo{job: testJob}
	diagRepo := &mockDiagnosticsRepo{}
	redisMock := &mockCheckStatusRedis{event: &event}

	i := newCheckStatusJob(jobRepo, diagRepo, redisMock)

	_, err := i.Reconcile(context.Background(), jobID)
	require.NoError(t, err)

	assert.Equal(t, 1, diagRepo.saveCalls)
	assert.Equal(t, jobID, diagRepo.lastJobID)
	assert.Equal(t, event.WorkflowID, diagRepo.lastWorkflowID)
	require.Len(t, diagRepo.lastFailedNodes, 2)
	assert.Equal(t, "internal.invariant_violation", diagRepo.lastFailedNodes[0].Code())
	assert.Equal(t, "internal.unclassified", diagRepo.lastFailedNodes[1].Code())
	require.Len(t, diagRepo.lastAggregated, 1)
	assert.Equal(t, "gltf.zero_face_solid", diagRepo.lastAggregated[0].Code())
	require.NotNil(t, diagRepo.lastDropped)
	assert.Equal(t, uint64(2), *diagRepo.lastDropped)

	assert.Equal(t, 1, redisMock.deleteCalls)

	assert.Equal(t, job.StatusFailed, jobRepo.job.Status())
	assert.GreaterOrEqual(t, jobRepo.saveCalls, 1)
}

func TestJob_Reconcile_PersistFailure_RetainsEvent(t *testing.T) {
	event := loadJobCompleteEventFixture(t)
	jobID := id.MustJobID(event.JobID)
	testJob := job.NewJob(jobID, nil, accountsid.NewWorkspaceID(), "")

	jobRepo := &mockCheckStatusJobRepo{job: testJob}
	diagRepo := &mockDiagnosticsRepo{saveErr: errors.New("mongo down")}
	redisMock := &mockCheckStatusRedis{event: &event}

	i := newCheckStatusJob(jobRepo, diagRepo, redisMock)

	_, err := i.Reconcile(context.Background(), jobID)
	require.NoError(t, err)

	assert.Equal(t, 1, diagRepo.saveCalls)
	// Delete is skipped on failure so a later poll can retry against the same event.
	assert.Equal(t, 0, redisMock.deleteCalls)

	assert.Equal(t, job.StatusFailed, jobRepo.job.Status())
	assert.GreaterOrEqual(t, jobRepo.saveCalls, 1)
}

func TestJob_Reconcile_OldWireEvent_Unchanged(t *testing.T) {
	// An engine build predating diagnostics: all three fields absent.
	jobID := id.NewJobID()
	testJob := job.NewJob(jobID, nil, accountsid.NewWorkspaceID(), "")

	// With no GCPJobID the worker status alone drives the job terminal.
	event := &gateway.JobCompleteEvent{
		Timestamp: time.Now(),
		JobID:     jobID.String(),
		Result:    "failed",
	}

	jobRepo := &mockCheckStatusJobRepo{job: testJob}
	diagRepo := &mockDiagnosticsRepo{}
	redisMock := &mockCheckStatusRedis{event: event}

	i := newCheckStatusJob(jobRepo, diagRepo, redisMock)

	_, err := i.Reconcile(context.Background(), jobID)
	require.NoError(t, err)

	assert.Equal(t, 0, diagRepo.saveCalls)
	assert.Equal(t, 1, redisMock.deleteCalls)
	assert.Equal(t, job.StatusFailed, jobRepo.job.Status())
}

func TestJob_persistTerminalDiagnostics(t *testing.T) {
	ctx := context.Background()
	jobID := id.NewJobID()

	t.Run("nil event is a no-op", func(t *testing.T) {
		diagRepo := &mockDiagnosticsRepo{}
		i := &Job{nodeDiagnosticsRepo: diagRepo}
		assert.NoError(t, i.persistTerminalDiagnostics(ctx, jobID, nil))
		assert.Equal(t, 0, diagRepo.saveCalls)
	})

	t.Run("old-wire event (all three fields empty) is a no-op", func(t *testing.T) {
		diagRepo := &mockDiagnosticsRepo{}
		i := &Job{nodeDiagnosticsRepo: diagRepo}
		event := &gateway.JobCompleteEvent{JobID: jobID.String(), Result: "success"}
		assert.NoError(t, i.persistTerminalDiagnostics(ctx, jobID, event))
		assert.Equal(t, 0, diagRepo.saveCalls)
	})

	t.Run("nil nodeDiagnosticsRepo is a no-op, not a crash", func(t *testing.T) {
		i := &Job{nodeDiagnosticsRepo: nil}
		event := &gateway.JobCompleteEvent{
			JobID:       jobID.String(),
			Result:      "failed",
			FailedNodes: []gateway.WireDiagnostic{{Code: "internal.unclassified", Category: "internal", Severity: "warn", Message: "x"}},
		}
		assert.NoError(t, i.persistTerminalDiagnostics(ctx, jobID, event))
	})

	t.Run("repo error propagates", func(t *testing.T) {
		diagRepo := &mockDiagnosticsRepo{saveErr: errors.New("boom")}
		i := &Job{nodeDiagnosticsRepo: diagRepo}
		event := &gateway.JobCompleteEvent{
			JobID:       jobID.String(),
			Result:      "failed",
			FailedNodes: []gateway.WireDiagnostic{{Code: "internal.unclassified", Category: "internal", Severity: "warn", Message: "x"}},
		}
		assert.Error(t, i.persistTerminalDiagnostics(ctx, jobID, event))
	})
}

func (m *mockCheckStatusFile) ResolveIntermediateDataURI(context.Context, string, string) (string, bool, error) {
	return "", false, nil
}
func (m *mockCheckStatusFile) GetFeatureViewUploadURI(string, string) string {
	return ""
}
func (m *mockCheckStatusFile) GetFeatureViewReportUploadURI(string, string, string) string {
	return ""
}
func (m *mockCheckStatusFile) GetFeatureViewURL(string, string, string) string {
	return ""
}
func (m *mockCheckStatusFile) ReadFeatureViewReport(context.Context, string, string, string) (io.ReadCloser, error) {
	return nil, rerror.ErrNotFound
}
func (m *mockCheckStatusFile) DeleteFeatureViewReport(context.Context, string, string, string) error {
	panic("unused")
}
func (m *mockCheckStatusFile) CheckFeatureViewFileExists(context.Context, string, string, string) (bool, error) {
	panic("unused")
}

func (m *mockCloudRunWorker) RenderView(context.Context, gateway.RenderViewParam) (gateway.JobStatus, error) {
	return gateway.JobStatusCompleted, nil
}

func TestJob_RunCloudRunWorker_ReportsARunNotStarted(t *testing.T) {
	t.Parallel()

	run := func(t *testing.T, runErr error) bool {
		t.Helper()
		pending, err := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusPending).StartedAt(time.Now()).Build()
		require.NoError(t, err)
		i := newCheckStatusJob(&mockCheckStatusJobRepo{job: pending}, &mockDiagnosticsRepo{}, &mockCheckStatusRedis{})
		done := make(chan struct{})
		i.cloudRunWorker = &mockCloudRunWorker{runJob: func(context.Context, gateway.RunJobParam) (gateway.JobStatus, error) {
			defer close(done)
			return gateway.JobStatusFailed, runErr
		}}
		notStarted := make(chan struct{}, 1)

		i.RunCloudRunWorker(pending, gateway.RunJobParam{JobID: pending.ID()}, func() { notStarted <- struct{}{} })

		<-done
		select {
		case <-notStarted:
			return true
		case <-time.After(200 * time.Millisecond):
			return false
		}
	}

	t.Run("a run the worker refused is reported", func(t *testing.T) {
		t.Parallel()

		assert.True(t, run(t, fmt.Errorf("%w: http 400", gateway.ErrRunNotStarted)))
	})

	t.Run("a run that may have started is not", func(t *testing.T) {
		t.Parallel()

		assert.False(t, run(t, errors.New("connection reset")))
	})
}

func (m *mockCheckStatusRedis) ReadLogsAfter(_ context.Context, _ id.JobID, cursor string) ([]*pkglog.Log, string, error) {
	return nil, cursor, nil
}

func (m *mockCheckStatusRedis) ReadUserFacingLogsAfter(_ context.Context, _ id.JobID, cursor string) ([]*userfacinglog.UserFacingLog, string, error) {
	return nil, cursor, nil
}
