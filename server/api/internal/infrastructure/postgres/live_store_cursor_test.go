package postgres_test

import (
	"context"
	"fmt"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/pgtest"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func insertStoredAt(t *testing.T, pool *pgxpool.Pool, table string, jobID id.JobID, ts, storedAt time.Time, msg string) {
	t.Helper()
	_, err := pool.Exec(context.Background(),
		fmt.Sprintf(`INSERT INTO %s (job_id, workflow_id, ts, level, message, payload_hash, created_at)
		 VALUES ($1, '5b0f6a1e-3c2d-4e8f-9a7b-1c2d3e4f5a6b', $2, 'INFO', $3, $4, $5)`, table),
		jobID.String(), ts, []byte(msg), []byte(fmt.Sprintf("%s-%d", msg, time.Now().UnixNano())), storedAt)
	require.NoError(t, err)
}

func TestLiveStore_ReadUserFacingLogsAfter(t *testing.T) {
	t.Parallel()
	pool := pgtest.Connect(t)(t)
	ctx := context.Background()
	s := postgres.NewLiveStore(pool)

	jid := id.NewJobID()
	stored := time.Now().Add(-time.Minute)
	insertStoredAt(t, pool, "job_user_facing_logs", jid, stored, stored, "first")
	insertStoredAt(t, pool, "job_user_facing_logs", id.NewJobID(), stored, stored, "other job")

	got, cursor, err := s.ReadUserFacingLogsAfter(ctx, jid, "")
	require.NoError(t, err)
	require.Len(t, got, 1)
	assert.Equal(t, "first", got[0].Message())
	assert.NotEmpty(t, cursor)

	// Stamped long before the last read, stored after it.
	insertStoredAt(t, pool, "job_user_facing_logs", jid, stored.Add(-time.Hour), stored, "late")
	got, cursor2, err := s.ReadUserFacingLogsAfter(ctx, jid, cursor)
	require.NoError(t, err)
	require.Len(t, got, 1)
	assert.Equal(t, "late", got[0].Message())

	got, cursor3, err := s.ReadUserFacingLogsAfter(ctx, jid, cursor2)
	require.NoError(t, err)
	assert.Empty(t, got)
	assert.Equal(t, cursor2, cursor3)
}

func TestLiveStore_ReadUserFacingLogsAfter_HoldsBackUnsettledRows(t *testing.T) {
	t.Parallel()
	pool := pgtest.Connect(t)(t)
	ctx := context.Background()
	s := postgres.NewLiveStore(pool)

	jid := id.NewJobID()
	insertStoredAt(t, pool, "job_user_facing_logs", jid, time.Now(), time.Now(), "just stored")

	got, cursor, err := s.ReadUserFacingLogsAfter(ctx, jid, "")
	require.NoError(t, err)
	assert.Empty(t, got)
	assert.Equal(t, "", cursor)
}

func TestLiveStore_ReadLogsAfter_Pages(t *testing.T) {
	t.Parallel()
	pool := pgtest.Connect(t)(t)
	ctx := context.Background()
	s := postgres.NewLiveStore(pool)

	jid := id.NewJobID()
	stored := time.Now().Add(-time.Minute)
	const n = 2500
	for i := range n {
		insertStoredAt(t, pool, "job_logs", jid, stored, stored, fmt.Sprintf("line %d", i))
	}

	got, _, err := s.ReadLogsAfter(ctx, jid, "")
	require.NoError(t, err)
	require.Len(t, got, n)
	assert.Equal(t, "line 0", got[0].Message())
	assert.Equal(t, fmt.Sprintf("line %d", n-1), got[n-1].Message())
}

func TestLiveStore_ReadLogsAfter_InvalidCursor(t *testing.T) {
	t.Parallel()
	pool := pgtest.Connect(t)(t)
	_, _, err := postgres.NewLiveStore(pool).ReadLogsAfter(context.Background(), id.NewJobID(), "not-a-number")
	assert.Error(t, err)
}
