package interactor

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/project"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestJob_FindRecentDebugRuns(t *testing.T) {
	ctx := context.Background()
	now := time.Date(2026, 12, 3, 12, 0, 0, 0, time.UTC)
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
	recent := save(now.Add(-time.Hour))
	save(now.Add(-interfaces.RecentDebugRunWindow - time.Minute))

	newJob := func(checker *recordingChecker) *Job {
		return &Job{
			jobRepo:           jobRepo,
			projectRepo:       projectRepo,
			permissionChecker: checker,
			now:               func() time.Time { return now },
		}
	}

	t.Run("returns the window's runs after checking job read on the project's workspace", func(t *testing.T) {
		checker := &recordingChecker{allow: true}
		got, err := newJob(checker).FindRecentDebugRuns(ctx, pid)
		require.NoError(t, err)
		require.Len(t, got, 1)
		assert.Equal(t, recent, got[0].ID())
		assert.Equal(t, rbac.ResourceJob, checker.gotResource)
		assert.Equal(t, rbac.ActionRead, checker.gotAction)
		assert.Equal(t, []accountsid.WorkspaceID{ws}, checker.gotWorkspace)
	})

	t.Run("refuses a caller who cannot read the workspace's jobs", func(t *testing.T) {
		got, err := newJob(&recordingChecker{allow: false}).FindRecentDebugRuns(ctx, pid)
		require.Error(t, err)
		assert.Nil(t, got)
	})

	t.Run("reports a missing project as not found", func(t *testing.T) {
		got, err := newJob(&recordingChecker{allow: true}).FindRecentDebugRuns(ctx, id.NewProjectID())
		assert.ErrorIs(t, err, rerror.ErrNotFound)
		assert.Nil(t, got)
	})
}
