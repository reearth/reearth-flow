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

// JobFindIDsToReconcile checks which jobs are listed for a sweep, and in what order.
func JobFindIDsToReconcile(t *testing.T, newRepo func(*testing.T) repo.Job) {
	t.Helper()
	ctx := context.Background()
	// Whole seconds, so times compare the same in every backend.
	now := time.Now().UTC().Truncate(time.Second)
	url := "https://example.com/hook"

	save := func(t *testing.T, r repo.Job, status job.Status, startedAt time.Time, edit func(*job.Job)) id.JobID {
		t.Helper()
		j := job.New().NewID().Workspace(accountsid.NewWorkspaceID()).Status(status).StartedAt(startedAt).MustBuild()
		if edit != nil {
			edit(j)
		}
		require.NoError(t, r.Save(ctx, j))
		return j.ID()
	}

	t.Run("lists unfinished jobs and finished ones still owing something, oldest first", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		pending := save(t, r, job.StatusPending, now.Add(-5*time.Hour), nil)
		running := save(t, r, job.StatusRunning, now.Add(-4*time.Hour), nil)
		artifacts := save(t, r, job.StatusFailed, now.Add(-3*time.Hour), func(j *job.Job) { j.SetArtifactsPending(true) })
		webhook := save(t, r, job.StatusCompleted, now.Add(-2*time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		save(t, r, job.StatusCompleted, now.Add(-time.Hour), nil)
		save(t, r, job.StatusCancelled, now.Add(-time.Hour), nil)
		sent := save(t, r, job.StatusCompleted, now.Add(-time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		require.NoError(t, r.MarkNotified(ctx, sent, now))

		got, err := r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now, 10)

		require.NoError(t, err)
		assert.Equal(t, id.JobIDList{pending, running, artifacts, webhook}, got)
	})

	t.Run("leaves out jobs started before since", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		save(t, r, job.StatusRunning, now.Add(-25*time.Hour), nil)
		recent := save(t, r, job.StatusRunning, now.Add(-23*time.Hour), nil)

		got, err := r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now, 10)

		require.NoError(t, err)
		assert.Equal(t, id.JobIDList{recent}, got)
	})

	t.Run("returns at most limit", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		oldest := save(t, r, job.StatusRunning, now.Add(-3*time.Hour), nil)
		next := save(t, r, job.StatusRunning, now.Add(-2*time.Hour), nil)
		save(t, r, job.StatusRunning, now.Add(-time.Hour), nil)

		got, err := r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now, 2)

		require.NoError(t, err)
		assert.Equal(t, id.JobIDList{oldest, next}, got)
	})

	t.Run("lists jobs never swept first, then the least recently swept", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		sweptLong := save(t, r, job.StatusRunning, now.Add(-4*time.Hour), nil)
		sweptRecently := save(t, r, job.StatusRunning, now.Add(-3*time.Hour), nil)
		neverSwept := save(t, r, job.StatusRunning, now.Add(-time.Hour), nil)
		require.NoError(t, r.MarkSwept(ctx, sweptRecently, now.Add(-time.Minute)))
		require.NoError(t, r.MarkSwept(ctx, sweptLong, now.Add(-time.Hour)))

		got, err := r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now, 10)

		require.NoError(t, err)
		assert.Equal(t, id.JobIDList{neverSwept, sweptLong, sweptRecently}, got)
	})

	t.Run("leaves out a webhook held for a retry until the hold lapses", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		held := save(t, r, job.StatusCompleted, now.Add(-2*time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		require.NoError(t, r.DeferNotification(ctx, held, now.Add(time.Hour)))

		got, err := r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now, 10)
		require.NoError(t, err)
		assert.Empty(t, got)

		got, err = r.FindIDsToReconcile(ctx, now.Add(-24*time.Hour), now.Add(2*time.Hour), 10)
		require.NoError(t, err)
		assert.Equal(t, id.JobIDList{held}, got)
	})

	t.Run("a held webhook cannot be claimed until the hold lapses", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		held := save(t, r, job.StatusCompleted, now.Add(-2*time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		require.NoError(t, r.DeferNotification(ctx, held, now.Add(time.Hour)))

		claimed, err := r.ClaimNotification(ctx, held, now, now.Add(time.Minute))
		require.NoError(t, err)
		assert.False(t, claimed)

		claimed, err = r.ClaimNotification(ctx, held, now.Add(2*time.Hour), now.Add(2*time.Hour+time.Minute))
		require.NoError(t, err)
		assert.True(t, claimed)
	})

	t.Run("deferring a sent webhook does not make it claimable", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		sent := save(t, r, job.StatusCompleted, now.Add(-2*time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		require.NoError(t, r.MarkNotified(ctx, sent, now))

		require.NoError(t, r.DeferNotification(ctx, sent, now.Add(-time.Hour)))

		claimed, err := r.ClaimNotification(ctx, sent, now, now.Add(time.Minute))
		require.NoError(t, err)
		assert.False(t, claimed)
	})

	t.Run("a late defer after a stale save keeps a sent webhook unclaimable", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		sent := save(t, r, job.StatusCompleted, now.Add(-2*time.Hour), func(j *job.Job) { j.SetNotificationURL(&url) })
		found, err := r.FindByID(ctx, sent)
		require.NoError(t, err)
		stale := *found // a copy, since some repos hand out the stored job
		require.NoError(t, r.MarkNotified(ctx, sent, now))
		require.NoError(t, r.Save(ctx, &stale))

		require.NoError(t, r.DeferNotification(ctx, sent, now.Add(time.Minute)))

		claimed, err := r.ClaimNotification(ctx, sent, now.Add(time.Hour), now.Add(time.Hour+time.Minute))
		require.NoError(t, err)
		assert.False(t, claimed, "the defer must not replace the sent webhook's claim with a shorter one")
	})
}
