package repotest

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// JobWorkflowURL checks that a job keeps the workflow file it ran.
func JobWorkflowURL(t *testing.T, newRepo func(*testing.T) repo.Job) {
	t.Helper()
	ctx := context.Background()
	const u = "https://example.com/workflows/run.json"

	t.Run("keeps the workflow the job ran", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusPending).
			StartedAt(time.Now()).WorkflowURL(u).MustBuild()
		require.NoError(t, r.Save(ctx, j))

		got, err := r.FindByID(ctx, j.ID())

		require.NoError(t, err)
		assert.Equal(t, u, got.WorkflowURL())
	})

	t.Run("keeps it in the recent debug runs list", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		pid := id.NewProjectID()
		debug := true
		j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).ProjectID(&pid).Debug(&debug).
			Status(job.StatusCompleted).StartedAt(time.Now()).WorkflowURL(u).MustBuild()
		require.NoError(t, r.Save(ctx, j))

		got, err := r.FindRecentDebugByProject(ctx, pid, time.Now().Add(-time.Hour), 10)

		require.NoError(t, err)
		require.Len(t, got, 1)
		assert.Equal(t, u, got[0].WorkflowURL())
	})

	t.Run("a job from before it was recorded has none", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(job.StatusPending).
			StartedAt(time.Now()).MustBuild()
		require.NoError(t, r.Save(ctx, j))

		got, err := r.FindByID(ctx, j.ID())

		require.NoError(t, err)
		assert.Empty(t, got.WorkflowURL())
	})
}
