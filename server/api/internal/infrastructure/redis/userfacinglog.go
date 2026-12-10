package redis

import (
	"context"
	"encoding/json"
	"fmt"
	"time"

	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
	reearth_log "github.com/reearth/reearthx/log"
)

type UserFacingLogEntry struct {
	WorkflowID string          `json:"workflowId"`
	JobID      string          `json:"jobId"`
	Timestamp  time.Time       `json:"timestamp"`
	Level      string          `json:"level"`
	NodeID     *string         `json:"nodeId,omitempty"`
	NodeName   *string         `json:"nodeName,omitempty"`
	Message    string          `json:"message"`
	Metadata   json.RawMessage `json:"metadata,omitempty"`
}

func ToUserFacingLogEntry(l *userfacinglog.UserFacingLog) *UserFacingLogEntry {
	if l == nil {
		return nil
	}

	return &UserFacingLogEntry{
		JobID:     l.JobID().String(),
		Timestamp: l.Timestamp().UTC(),
		Level:     string(l.Level()),
		NodeID:    l.NodeID(),
		NodeName:  l.NodeName(),
		Message:   l.Message(),
		Metadata:  l.Metadata(),
	}
}

func (e *UserFacingLogEntry) ToDomain() (*userfacinglog.UserFacingLog, error) {
	jid, err := id.JobIDFrom(e.JobID)
	if err != nil {
		return nil, err
	}

	var level userfacinglog.LogLevel
	switch e.Level {
	case "info", "INFO":
		level = userfacinglog.LogLevelInfo
	case "success", "SUCCESS":
		level = userfacinglog.LogLevelSuccess
	case "error", "ERROR":
		level = userfacinglog.LogLevelError
	default:
		level = userfacinglog.LogLevelInfo
	}

	return userfacinglog.NewUserFacingLogWithDetails(
		jid,
		e.Timestamp.UTC(),
		level,
		e.NodeID,
		e.NodeName,
		e.Message,
		e.Metadata,
	), nil
}

func (r *redisLog) GetUserFacingLogs(
	ctx context.Context,
	since time.Time,
	until time.Time,
	jobID id.JobID,
) ([]*userfacinglog.UserFacingLog, error) {
	sinceUTC := since.UTC()
	untilUTC := until.UTC()

	var result []*userfacinglog.UserFacingLog
	err := r.readJobStream(ctx, userFacingLogStreamKey(jobID), since, func(val string) {
		entry, domainLog := decodeUserFacingLog(ctx, val)
		if domainLog == nil {
			return
		}
		entryTimestampUTC := entry.Timestamp.UTC()
		if entryTimestampUTC.Before(sinceUTC) || entryTimestampUTC.After(untilUTC) {
			return
		}
		result = append(result, domainLog)
	})
	if err != nil {
		return nil, err
	}

	return result, nil
}

func (r *redisLog) ReadUserFacingLogsAfter(ctx context.Context, jobID id.JobID, cursor string) ([]*userfacinglog.UserFacingLog, string, error) {
	var result []*userfacinglog.UserFacingLog
	next, err := r.readStreamAfter(ctx, userFacingLogStreamKey(jobID), cursor, func(val string) {
		if _, domainLog := decodeUserFacingLog(ctx, val); domainLog != nil {
			result = append(result, domainLog)
		}
	})
	if err != nil {
		return nil, "", err
	}
	return result, next, nil
}

func userFacingLogStreamKey(jobID id.JobID) string {
	return fmt.Sprintf("userfacinglog:%s", jobID.String())
}

func decodeUserFacingLog(ctx context.Context, val string) (*UserFacingLogEntry, *userfacinglog.UserFacingLog) {
	var entry UserFacingLogEntry
	if err := json.Unmarshal([]byte(val), &entry); err != nil {
		reearth_log.Warnfc(ctx, "gql: failed to unmarshal user-facing log entry: %s", val)
		return nil, nil
	}
	domainLog, err := entry.ToDomain()
	if err != nil {
		reearth_log.Warnfc(ctx, "gql: failed to convert user-facing log entry to domain: %v", err)
		return nil, nil
	}
	return &entry, domainLog
}
