package postgres

import (
	"context"
	"encoding/json"
	"fmt"
	"strconv"

	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/gen"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/log"
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
)

const cursorPageSize = 1000

func parseIDCursor(cursor string) (int64, error) {
	if cursor == "" {
		return 0, nil
	}
	n, err := strconv.ParseInt(cursor, 10, 64)
	if err != nil {
		return 0, fmt.Errorf("invalid live log cursor %q: %w", cursor, err)
	}
	return n, nil
}

func (s *LiveStore) ReadLogsAfter(ctx context.Context, jobID id.JobID, cursor string) ([]*log.Log, string, error) {
	after, err := parseIDCursor(cursor)
	if err != nil {
		return nil, "", err
	}
	var result []*log.Log
	for {
		rows, err := s.q.ListJobLogsAfter(ctx, gen.ListJobLogsAfterParams{
			JobID:   jobID.String(),
			AfterID: after,
			MaxRows: cursorPageSize,
		})
		if err != nil {
			return nil, "", fmt.Errorf("failed to list job logs after cursor: %w", err)
		}
		for _, r := range rows {
			result = append(result, toLog(ctx, jobID, r.NodeID, r.Ts, r.Level, string(r.Message)))
			after = r.ID
		}
		if len(rows) < cursorPageSize {
			break
		}
	}
	return result, idCursor(after, cursor), nil
}

func (s *LiveStore) ReadUserFacingLogsAfter(ctx context.Context, jobID id.JobID, cursor string) ([]*userfacinglog.UserFacingLog, string, error) {
	after, err := parseIDCursor(cursor)
	if err != nil {
		return nil, "", err
	}
	var result []*userfacinglog.UserFacingLog
	for {
		rows, err := s.q.ListJobUserFacingLogsAfter(ctx, gen.ListJobUserFacingLogsAfterParams{
			JobID:   jobID.String(),
			AfterID: after,
			MaxRows: cursorPageSize,
		})
		if err != nil {
			return nil, "", fmt.Errorf("failed to list user-facing logs after cursor: %w", err)
		}
		for _, r := range rows {
			result = append(result, userfacinglog.NewUserFacingLogWithDetails(
				jobID,
				r.Ts.UTC(),
				toUserFacingLogLevel(r.Level),
				r.NodeID,
				r.NodeName,
				string(r.Message),
				json.RawMessage(r.Metadata),
			))
			after = r.ID
		}
		if len(rows) < cursorPageSize {
			break
		}
	}
	return result, idCursor(after, cursor), nil
}

func idCursor(after int64, prev string) string {
	if after == 0 {
		return prev
	}
	return strconv.FormatInt(after, 10)
}
