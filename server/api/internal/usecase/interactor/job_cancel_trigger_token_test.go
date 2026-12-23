package interactor

import (
	"context"
	"sync"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type actingCall struct {
	resource, action string
	actingUser       accountsid.UserID
	acting           bool
}

type actingRecorder struct {
	err     error
	calls   []actingCall
	mu      sync.Mutex
	allowed bool
}

func (c *actingRecorder) CheckPermission(ctx context.Context, resource, action string, _ ...accountsid.WorkspaceID) (bool, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	uid, acting := adapter.ActingUser(ctx)
	c.calls = append(c.calls, actingCall{resource: resource, action: action, actingUser: uid, acting: acting})
	return c.allowed, c.err
}

type cancelFixture struct {
	jobs    *memory.Job
	checker *actingRecorder
	i       *Job
	trigger *trigger.Trigger
	job     *job.Job
	token   string
	creator accountsid.UserID
}

func newCancelFixture(t *testing.T, withCreator bool) *cancelFixture {
	t.Helper()
	ctx := context.Background()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()
	creator := accountsid.NewUserID()

	b := trigger.New().NewID().Workspace(wid).Deployment(did).
		Description("api").EventSource(trigger.EventSourceTypeAPIDriven)
	if withCreator {
		b = b.CreatedBy(&creator)
	}
	tr := b.MustBuild()
	token := tr.GenerateAuthToken()
	triggers := memory.NewTrigger()
	require.NoError(t, triggers.Save(ctx, tr))

	running := job.StatusRunning
	tid := tr.ID()
	j := job.New().NewID().Workspace(wid).Deployment(&did).Trigger(&tid).GCPJobID("gcp-1").
		Status(job.StatusRunning).BatchStatus(&running).StartedAt(time.Now()).MustBuild()
	jobs := memory.NewJob()
	require.NoError(t, jobs.Save(ctx, j))

	checker := &actingRecorder{allowed: true}
	i := newReconcileJob(jobs, &reconcileLiveStore{}, &reconcileBatch{status: gateway.JobStatusRunning}, &recordingNotifier{})
	i.triggerRepo = triggers
	i.permissionChecker = checker

	return &cancelFixture{jobs: jobs, checker: checker, i: i, trigger: tr, job: j, token: token, creator: creator}
}

func (f *cancelFixture) cancel(p interfaces.CancelWithTriggerTokenParam) (*job.Job, error) {
	return f.i.CancelWithTriggerToken(context.Background(), p)
}

func (f *cancelFixture) param() interfaces.CancelWithTriggerTokenParam {
	return interfaces.CancelWithTriggerTokenParam{JobID: f.job.ID(), TriggerID: f.trigger.ID(), Token: f.token}
}

func (f *cancelFixture) assertStillRunning(t *testing.T) {
	t.Helper()
	stored, err := f.jobs.FindByID(context.Background(), f.job.ID())
	require.NoError(t, err)
	assert.Equal(t, job.StatusRunning, stored.Status())
}

func TestJob_CancelWithTriggerToken(t *testing.T) {
	t.Parallel()

	t.Run("a valid token cancels as the trigger's creator, with one job:any check", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)

		got, err := f.cancel(f.param())

		require.NoError(t, err)
		assert.Equal(t, job.StatusCancelled, got.Status())
		require.Len(t, f.checker.calls, 1)
		assert.Equal(t, actingCall{resource: rbac.ResourceJob, action: rbac.ActionAny, actingUser: f.creator, acting: true}, f.checker.calls[0])
	})

	t.Run("a wrong token is refused before any permission check", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)
		p := f.param()
		p.Token = trigger.AuthTokenPrefix + "wrong"

		_, err := f.cancel(p)

		assert.ErrorIs(t, err, interfaces.ErrInvalidTriggerToken)
		assert.Empty(t, f.checker.calls)
		f.assertStillRunning(t)
	})

	t.Run("an unknown trigger looks the same as a wrong token", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)
		p := f.param()
		p.TriggerID = id.NewTriggerID()

		_, err := f.cancel(p)

		assert.ErrorIs(t, err, interfaces.ErrInvalidTriggerToken)
		assert.Empty(t, f.checker.calls)
	})

	t.Run("a trigger with no creator cannot act for anyone", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, false)

		_, err := f.cancel(f.param())

		assert.ErrorIs(t, err, trigger.ErrNoCreator)
		assert.Empty(t, f.checker.calls)
		f.assertStillRunning(t)
	})

	otherTrigger := id.NewTriggerID()
	for name, startedBy := range map[string]*id.TriggerID{
		"a job another trigger of the deployment started is refused before any permission check": &otherTrigger,
		"a job started by hand is refused before any permission check":                           nil,
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			f := newCancelFixture(t, true)
			did := f.trigger.Deployment()
			j := job.New().NewID().Workspace(f.trigger.Workspace()).Deployment(&did).Trigger(startedBy).
				Status(job.StatusRunning).MustBuild()
			require.NoError(t, f.jobs.Save(context.Background(), j))
			p := f.param()
			p.JobID = j.ID()

			_, err := f.cancel(p)

			assert.ErrorIs(t, err, interfaces.ErrJobNotStartedByTrigger)
			assert.Empty(t, f.checker.calls)
		})
	}

	t.Run("an unknown job answers like a job the trigger did not start", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)
		p := f.param()
		p.JobID = id.NewJobID()

		_, err := f.cancel(p)

		assert.ErrorIs(t, err, interfaces.ErrJobNotStartedByTrigger)
		assert.Empty(t, f.checker.calls)
	})

	t.Run("a creator who may not cancel is denied", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)
		f.checker.allowed = false

		_, err := f.cancel(f.param())

		assert.ErrorIs(t, err, interfaces.ErrOperationDenied)
		f.assertStillRunning(t)
	})

	t.Run("a checker that cannot act for the creator refuses the cancel", func(t *testing.T) {
		t.Parallel()
		f := newCancelFixture(t, true)
		f.checker.err = gateway.ErrNoPrincipal

		_, err := f.cancel(f.param())

		assert.ErrorIs(t, err, gateway.ErrNoPrincipal)
		f.assertStillRunning(t)
	})
}

func TestCheckPermission_ActingVerdictIsNotServedToAnAnonymousCheck(t *testing.T) {
	t.Parallel()

	ctx := adapter.AttachPermissionVerdictMemo(context.Background())
	creator := accountsid.NewUserID()
	tr := trigger.New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
		Description("api").EventSource(trigger.EventSourceTypeAPIDriven).CreatedBy(&creator).MustBuild()
	authority, err := tr.Authorize(tr.GenerateAuthToken())
	require.NoError(t, err)
	checker := &actingRecorder{allowed: true}

	require.NoError(t, checkPermission(adapter.AttachActingUser(ctx, authority), checker, rbac.ResourceJob, rbac.ActionAny, tr.Workspace()))
	checker.allowed = false
	err = checkPermission(ctx, checker, rbac.ResourceJob, rbac.ActionAny, tr.Workspace())

	assert.ErrorIs(t, err, interfaces.ErrOperationDenied)
	assert.Len(t, checker.calls, 2, "the anonymous check is decided on its own")
}
