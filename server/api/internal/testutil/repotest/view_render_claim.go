package repotest

import (
	"context"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// ViewRenderClaim checks that a view has at most one live claim, that only its
// holder releases it, and that an expired claim can be taken over.
func ViewRenderClaim(t *testing.T, newRepo func(*testing.T) repo.ViewRenderClaim) {
	t.Helper()
	ctx := context.Background()
	newView := func() repo.ViewKey {
		return repo.ViewKey{JobID: id.NewJobID(), FileID: "port.default", Key: "view-key"}
	}

	t.Run("the first claim wins and a live claim is not taken over", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()

		won, err := r.Claim(ctx, view, "a", time.Minute)
		require.NoError(t, err)
		assert.True(t, won)

		won, err = r.Claim(ctx, view, "b", time.Minute)
		require.NoError(t, err)
		assert.False(t, won)
	})

	t.Run("claims on other views are separate", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()
		_, err := r.Claim(ctx, view, "a", time.Minute)
		require.NoError(t, err)

		for _, other := range []repo.ViewKey{
			{JobID: id.NewJobID(), FileID: view.FileID, Key: view.Key},
			{JobID: view.JobID, FileID: "other.default", Key: view.Key},
			{JobID: view.JobID, FileID: view.FileID, Key: "other-key"},
		} {
			won, err := r.Claim(ctx, other, "b", time.Minute)
			require.NoError(t, err)
			assert.True(t, won, "%+v", other)
		}
	})

	t.Run("finds a live claim with when it started", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()
		before := time.Now().Add(-time.Second)
		_, err := r.Claim(ctx, view, "a", time.Minute)
		require.NoError(t, err)

		got, err := r.FindLive(ctx, view)

		require.NoError(t, err)
		require.NotNil(t, got)
		assert.True(t, got.StartedAt.After(before), "started at %v", got.StartedAt)
		assert.Equal(t, time.Minute, got.ExpiresAt.Sub(got.StartedAt).Round(time.Millisecond))
	})

	t.Run("finds nothing for an unclaimed view", func(t *testing.T) {
		t.Parallel()
		got, err := newRepo(t).FindLive(ctx, newView())
		require.NoError(t, err)
		assert.Nil(t, got)
	})

	t.Run("an expired claim is not live and can be taken over", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()
		_, err := r.Claim(ctx, view, "a", 0)
		require.NoError(t, err)

		got, err := r.FindLive(ctx, view)
		require.NoError(t, err)
		assert.Nil(t, got)

		won, err := r.Claim(ctx, view, "b", time.Minute)
		require.NoError(t, err)
		assert.True(t, won)

		require.NoError(t, r.Release(ctx, view, "a"))
		got, err = r.FindLive(ctx, view)
		require.NoError(t, err)
		assert.NotNil(t, got, "the expired holder cannot release its successor's claim")
	})

	t.Run("only the holder releases a claim", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()
		_, err := r.Claim(ctx, view, "a", time.Minute)
		require.NoError(t, err)

		require.NoError(t, r.Release(ctx, view, "b"))
		got, err := r.FindLive(ctx, view)
		require.NoError(t, err)
		assert.NotNil(t, got)

		require.NoError(t, r.Release(ctx, view, "a"))
		got, err = r.FindLive(ctx, view)
		require.NoError(t, err)
		assert.Nil(t, got)

		won, err := r.Claim(ctx, view, "b", time.Minute)
		require.NoError(t, err)
		assert.True(t, won)
	})

	t.Run("releasing an unclaimed view is not an error", func(t *testing.T) {
		t.Parallel()
		assert.NoError(t, newRepo(t).Release(ctx, newView(), "a"))
	})

	t.Run("one of many concurrent claims wins", func(t *testing.T) {
		t.Parallel()
		r := newRepo(t)
		view := newView()

		const claimers = 8
		var wins atomic.Int32
		var wg sync.WaitGroup
		for n := range claimers {
			wg.Add(1)
			go func() {
				defer wg.Done()
				won, err := r.Claim(ctx, view, string(rune('a'+n)), time.Minute)
				assert.NoError(t, err)
				if won {
					wins.Add(1)
				}
			}()
		}
		wg.Wait()

		assert.Equal(t, int32(1), wins.Load())
	})
}
