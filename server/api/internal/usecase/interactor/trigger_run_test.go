package interactor

import (
	"context"
	"errors"
	"net/url"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/deployment"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/appx"
	"github.com/reearth/reearthx/usecasex"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// runBatch records submissions and fails a submission whose job has no saved record.
type runBatch struct {
	gateway.Batch
	jobs      repo.Job
	submitErr error
	// errName is the job name returned with submitErr, as Batch does when the outcome is unknown.
	errName   string
	submitted []id.JobID
	mu        sync.Mutex
}

func (b *runBatch) SubmitJob(ctx context.Context, jobID id.JobID, _ string, _ string, _ map[string]string, _ id.ProjectID, _ accountsid.WorkspaceID, _ *id.JobID, _ *uuid.UUID) (string, error) {
	if _, err := b.jobs.FindByID(ctx, jobID); err != nil {
		return "", errors.New("job submitted before its record was saved")
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	b.submitted = append(b.submitted, jobID)
	if b.submitErr != nil {
		return b.errName, b.submitErr
	}
	return "projects/p/locations/r/jobs/" + jobID.String(), nil
}

func (b *runBatch) GetJobStatus(context.Context, string) (gateway.JobStatus, error) {
	return gateway.JobStatusRunning, nil
}

func (b *runBatch) count() int {
	b.mu.Lock()
	defer b.mu.Unlock()
	return len(b.submitted)
}

type runFile struct {
	gateway.File
}

func (runFile) UploadMetadata(_ context.Context, jobID string, _ []string) (*url.URL, error) {
	return url.Parse("gs://bucket/metadata/" + jobID + ".json")
}

// monitoredJobs records which jobs were handed to monitoring without polling them.
type monitoredJobs struct {
	interfaces.Job
	ids []id.JobID
	mu  sync.Mutex
}

func (m *monitoredJobs) StartMonitoring(_ context.Context, j *job.Job, _ *string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.ids = append(m.ids, j.ID())
	return nil
}

func (m *monitoredJobs) count() int {
	m.mu.Lock()
	defer m.mu.Unlock()
	return len(m.ids)
}

// failingLastTriggered refuses every last triggered update.
type failingLastTriggered struct {
	repo.Trigger
}

func (failingLastTriggered) UpdateLastTriggered(context.Context, id.TriggerID, time.Time) error {
	return errors.New("write conflict")
}

type runFixture struct {
	ctx     context.Context
	repos   *repo.Container
	batch   *runBatch
	monitor *monitoredJobs
	trigger *trigger.Trigger
	i       interfaces.Trigger
}

func newRunFixture(t *testing.T, eventSource trigger.EventSourceType, wrap func(repo.Trigger) repo.Trigger) runFixture {
	t.Helper()

	ctx := adapter.AttachAuthInfo(context.Background(), &appx.AuthInfo{Token: "token"})
	ctx = adapter.AttachUser(ctx, accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild())

	wid := accountsid.NewWorkspaceID()
	d := deployment.New().NewID().Workspace(wid).WorkflowURL("gs://bucket/workflow.yaml").Version("v1").MustBuild()
	b := trigger.New().NewID().Workspace(wid).Deployment(d.ID()).Description("run").EventSource(eventSource).Enabled(true)
	if eventSource == "API_DRIVEN" {
		b = b.AuthToken("token123")
	} else {
		b = b.TimeInterval(trigger.TimeIntervalEveryDay)
	}
	trg := b.MustBuild()

	triggers := memory.NewTrigger()
	deployments := memory.NewDeployment()
	require.NoError(t, triggers.Save(ctx, trg))
	require.NoError(t, deployments.Save(ctx, d))

	repos := &repo.Container{
		Trigger:     triggers,
		Deployment:  deployments,
		Job:         memory.NewJob(),
		Parameter:   memory.NewParameter(),
		Transaction: &usecasex.NopTransaction{},
	}
	if wrap != nil {
		repos.Trigger = wrap(repos.Trigger)
	}
	batch := &runBatch{jobs: repos.Job}
	gateways := &gateway.Container{Batch: batch, File: runFile{}}
	allow := NewMockPermissionChecker(func(context.Context, *appx.AuthInfo, string, string, string) (bool, error) {
		return true, nil
	})
	monitor := &monitoredJobs{}

	return runFixture{
		ctx:     ctx,
		repos:   repos,
		batch:   batch,
		monitor: monitor,
		trigger: trg,
		i:       NewTrigger(repos, gateways, monitor, allow),
	}
}

func (f runFixture) runAPI() (*job.Job, error) {
	return f.i.ExecuteAPITrigger(f.ctx, interfaces.ExecuteAPITriggerParam{
		AuthenticationToken: "token123",
		TriggerID:           f.trigger.ID(),
	})
}

func TestTrigger_ExecuteAPITrigger_SavesJobBeforeSubmitting(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", nil)

	got, err := f.runAPI()
	require.NoError(t, err)

	saved, err := f.repos.Job.FindByID(f.ctx, got.ID())
	require.NoError(t, err)
	assert.Equal(t, "projects/p/locations/r/jobs/"+got.ID().String(), saved.GCPJobID())
	assert.Equal(t, 1, f.batch.count())

	trg, err := f.repos.Trigger.FindByID(f.ctx, f.trigger.ID())
	require.NoError(t, err)
	assert.NotNil(t, trg.LastTriggered())
}

func TestTrigger_ExecuteAPITrigger_ConcurrentRuns(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", nil)

	const runs = 4
	var wg sync.WaitGroup
	jobs := make([]*job.Job, runs)
	errs := make([]error, runs)
	for n := range runs {
		wg.Add(1)
		go func() {
			defer wg.Done()
			jobs[n], errs[n] = f.runAPI()
		}()
	}
	wg.Wait()

	for n := range runs {
		require.NoError(t, errs[n])
		saved, err := f.repos.Job.FindByID(f.ctx, jobs[n].ID())
		require.NoError(t, err)
		assert.NotEmpty(t, saved.GCPJobID())
	}
	assert.Equal(t, runs, f.batch.count())
	assert.Equal(t, runs, f.monitor.count())
}

func TestTrigger_ExecuteAPITrigger_LastTriggeredFailureKeepsRun(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", func(r repo.Trigger) repo.Trigger { return failingLastTriggered{r} })

	got, err := f.runAPI()
	require.NoError(t, err)

	saved, err := f.repos.Job.FindByID(f.ctx, got.ID())
	require.NoError(t, err)
	assert.NotEmpty(t, saved.GCPJobID())
	assert.Equal(t, 1, f.batch.count())
}

func TestTrigger_ExecuteAPITrigger_SubmitFailureMarksJobFailed(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", nil)
	f.batch.submitErr = errors.New("batch unavailable")

	got, err := f.runAPI()
	assert.ErrorIs(t, err, interfaces.ErrJobCreationFailed)
	assert.Nil(t, got)
	assert.Equal(t, 0, f.monitor.count())

	require.Equal(t, 1, f.batch.count())
	saved, err := f.repos.Job.FindByID(f.ctx, f.batch.submitted[0])
	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, saved.Status())
}

func TestTrigger_ExecuteAPITrigger_UnknownSubmitOutcomeKeepsJob(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", nil)
	f.batch.submitErr = errors.New("create timed out and lookup failed")
	f.batch.errName = "projects/p/locations/r/jobs/maybe"

	got, err := f.runAPI()
	require.NoError(t, err)

	saved, err := f.repos.Job.FindByID(f.ctx, got.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusPending, saved.Status())
	assert.Equal(t, "projects/p/locations/r/jobs/maybe", saved.GCPJobID())
	assert.Equal(t, 1, f.monitor.count())
}

func TestTrigger_ExecuteAPITrigger_DefiniteSubmitFailureWithNameMarksJobFailed(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "API_DRIVEN", nil)
	f.batch.submitErr = gateway.ErrJobNotSubmitted
	f.batch.errName = "projects/p/locations/r/jobs/none"

	_, err := f.runAPI()
	assert.ErrorIs(t, err, interfaces.ErrJobCreationFailed)

	saved, err := f.repos.Job.FindByID(f.ctx, f.batch.submitted[0])
	require.NoError(t, err)
	assert.Equal(t, job.StatusFailed, saved.Status())
	assert.Equal(t, 0, f.monitor.count())
}

func TestTrigger_ExecuteTimeDrivenTrigger_SavesJobBeforeSubmitting(t *testing.T) {
	t.Parallel()
	f := newRunFixture(t, "TIME_DRIVEN", nil)

	got, err := f.i.ExecuteTimeDrivenTrigger(f.ctx, interfaces.ExecuteTimeDrivenTriggerParam{TriggerID: f.trigger.ID()})
	require.NoError(t, err)

	saved, err := f.repos.Job.FindByID(f.ctx, got.ID())
	require.NoError(t, err)
	assert.NotEmpty(t, saved.GCPJobID())

	trg, err := f.repos.Trigger.FindByID(f.ctx, f.trigger.ID())
	require.NoError(t, err)
	assert.NotNil(t, trg.LastTriggered())
}

// countingJobs counts lookups of the job record.
type countingJobs struct {
	repo.Job
	mu      sync.Mutex
	lookups int
}

func (c *countingJobs) FindByID(ctx context.Context, jid id.JobID) (*job.Job, error) {
	c.mu.Lock()
	c.lookups++
	c.mu.Unlock()
	return c.Job.FindByID(ctx, jid)
}

func TestJob_MonitoringStopsWhenJobIsMissing(t *testing.T) {
	t.Parallel()

	jobs := &countingJobs{Job: memory.NewJob()}
	repos := &repo.Container{Job: jobs}
	i := NewJob(repos, &gateway.Container{Batch: &runBatch{jobs: jobs}}, nil).(*Job)
	i.monitorInterval = 10 * time.Millisecond
	j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusPending).MustBuild()

	done := make(chan struct{})
	go func() {
		i.runMonitoringLoop(context.Background(), j)
		close(done)
	}()

	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("monitoring kept running for a job that does not exist")
	}
	jobs.mu.Lock()
	defer jobs.mu.Unlock()
	assert.Equal(t, 1, jobs.lookups)
}
