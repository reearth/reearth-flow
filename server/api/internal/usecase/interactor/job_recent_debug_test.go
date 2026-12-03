package interactor

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/project"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

var recentDebugRunsNow = time.Date(2026, 12, 3, 12, 0, 0, 0, time.UTC)

type recentDebugRunsFixture struct {
	uc     *Job
	pid    id.ProjectID
	ws     accountsid.WorkspaceID
	recent id.JobID
}

// newRecentDebugRunsFixture saves a project with one debug run inside the
// window and one just outside it.
func newRecentDebugRunsFixture(t *testing.T, checker gateway.PermissionChecker) recentDebugRunsFixture {
	t.Helper()
	ctx := context.Background()
	ws := accountsid.NewWorkspaceID()
	proj := project.New().NewID().Workspace(ws).Name("p").MustBuild()
	pid := proj.ID()

	projectRepo := memory.NewProject()
	require.NoError(t, projectRepo.Save(ctx, proj))
	jobRepo := memory.NewJob()
	debug := true
	save := func(startedAt time.Time) id.JobID {
		j := job.New().NewID().Workspace(ws).ProjectID(&pid).Debug(&debug).
			Status(job.StatusCompleted).StartedAt(startedAt).MustBuild()
		require.NoError(t, jobRepo.Save(ctx, j))
		return j.ID()
	}
	recent := save(recentDebugRunsNow.Add(-time.Hour))
	save(recentDebugRunsNow.Add(-interfaces.RecentDebugRunWindow - time.Minute))

	return recentDebugRunsFixture{
		uc: &Job{
			jobRepo:           jobRepo,
			projectRepo:       projectRepo,
			permissionChecker: checker,
			now:               func() time.Time { return recentDebugRunsNow },
		},
		pid:    pid,
		ws:     ws,
		recent: recent,
	}
}

func TestJob_FindRecentDebugRuns(t *testing.T) {
	t.Parallel()

	t.Run("returns the window's runs after checking job read on the project's workspace", func(t *testing.T) {
		t.Parallel()
		checker := &recordingChecker{allow: true}
		f := newRecentDebugRunsFixture(t, checker)

		got, err := f.uc.FindRecentDebugRuns(context.Background(), f.pid)

		require.NoError(t, err)
		require.Len(t, got, 1)
		assert.Equal(t, f.recent, got[0].ID())
		assert.Equal(t, rbac.ResourceJob, checker.gotResource)
		assert.Equal(t, rbac.ActionRead, checker.gotAction)
		assert.Equal(t, []accountsid.WorkspaceID{f.ws}, checker.gotWorkspace)
	})

	t.Run("lets a reader see the runs", func(t *testing.T) {
		t.Parallel()
		f := newRecentDebugRunsFixture(t, policyChecker("reader"))

		got, err := f.uc.FindRecentDebugRuns(context.Background(), f.pid)

		require.NoError(t, err)
		assert.Len(t, got, 1)
	})

	t.Run("refuses a caller with no role in the workspace", func(t *testing.T) {
		t.Parallel()
		f := newRecentDebugRunsFixture(t, policyChecker(""))

		got, err := f.uc.FindRecentDebugRuns(context.Background(), f.pid)

		require.Error(t, err)
		assert.Nil(t, got)
	})

	t.Run("reports a missing project as not found", func(t *testing.T) {
		t.Parallel()
		f := newRecentDebugRunsFixture(t, &recordingChecker{allow: true})

		got, err := f.uc.FindRecentDebugRuns(context.Background(), id.NewProjectID())

		assert.ErrorIs(t, err, rerror.ErrNotFound)
		assert.Nil(t, got)
	})
}
