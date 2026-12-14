package postgres

import (
	"context"
	"testing"
	"time"

	"github.com/stretchr/testify/require"

	domainLog "github.com/reearth/reearth-flow/subscriber/pkg/log"
)

func TestStorage_SaveLogWaitsForJobInsertLock(t *testing.T) {
	t.Parallel()
	pool := newPool(t)
	ctx := context.Background()

	tx, err := pool.Begin(ctx)
	require.NoError(t, err)
	defer func() { _ = tx.Rollback(ctx) }()
	_, err = tx.Exec(ctx, serializeLogInsertSQL, "job_logs", "job-locked")
	require.NoError(t, err)

	saved := make(chan error, 1)
	go func() {
		saved <- NewStorage(pool).SaveLog(ctx, &domainLog.LogEvent{
			WorkflowID: testWorkflowID,
			JobID:      "job-locked",
			Timestamp:  time.Now(),
			LogLevel:   domainLog.LogLevelInfo,
			Message:    "waits",
		})
	}()

	select {
	case err := <-saved:
		t.Fatalf("insert did not wait for the job's lock: %v", err)
	case <-time.After(300 * time.Millisecond):
	}

	require.NoError(t, tx.Commit(ctx))
	select {
	case err := <-saved:
		require.NoError(t, err)
	case <-time.After(5 * time.Second):
		t.Fatal("insert did not finish after the lock was released")
	}
	require.Equal(t, 1, count(t, pool, `SELECT count(*) FROM job_logs WHERE job_id = 'job-locked'`))
}
