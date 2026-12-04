package redis_test

import (
	"context"
	"testing"
	"time"

	"github.com/go-redis/redismock/v9"
	goredis "github.com/redis/go-redis/v9"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/redis"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestRedisLog_ReadUserFacingLogsAfter(t *testing.T) {
	t.Parallel()

	jobID := id.NewJobID()
	streamKey := "userfacinglog:" + jobID.String()
	old := time.Now().UTC().Add(-time.Hour)
	entry := func(msg string) map[string]any {
		return map[string]any{"jobId": jobID.String(), "timestamp": old, "level": "info", "message": msg}
	}

	client, mock := redismock.NewClientMock()
	r, err := redis.NewRedisLog(client)
	require.NoError(t, err)

	mock.ExpectXRangeN(streamKey, "-", "+", 1000).SetVal([]goredis.XMessage{
		logMessage(t, "100-0", entry("a")),
		logMessage(t, "100-1", entry("a")),
		logMessage(t, "105-0", entry("b")),
	})
	got, cursor, err := r.ReadUserFacingLogsAfter(context.Background(), jobID, "")
	require.NoError(t, err)
	require.Len(t, got, 2, "a redelivered payload is read once")
	assert.Equal(t, "b", got[1].Message())
	assert.Equal(t, "105-0", cursor)

	mock.ExpectXRangeN(streamKey, "105-1", "+", 1000).SetVal(nil)
	got, next, err := r.ReadUserFacingLogsAfter(context.Background(), jobID, cursor)
	require.NoError(t, err)
	assert.Empty(t, got)
	assert.Equal(t, cursor, next)
	assert.NoError(t, mock.ExpectationsWereMet())
}

func TestRedisLog_ReadLogsAfter(t *testing.T) {
	t.Parallel()

	jobID := id.NewJobID()
	streamKey := "log:" + jobID.String()

	client, mock := redismock.NewClientMock()
	r, err := redis.NewRedisLog(client)
	require.NoError(t, err)

	mock.ExpectXRangeN(streamKey, "7-3", "+", 1000).SetVal([]goredis.XMessage{
		logMessage(t, "9-0", map[string]any{
			"jobId": jobID.String(), "timestamp": time.Now().UTC().Add(-time.Hour), "logLevel": "INFO", "message": "late",
		}),
	})
	got, cursor, err := r.ReadLogsAfter(context.Background(), jobID, "7-2")
	require.NoError(t, err)
	require.Len(t, got, 1)
	assert.Equal(t, "late", got[0].Message())
	assert.Equal(t, "9-0", cursor)
	assert.NoError(t, mock.ExpectationsWereMet())

	_, _, err = r.ReadLogsAfter(context.Background(), jobID, "garbage")
	assert.Error(t, err)
}
