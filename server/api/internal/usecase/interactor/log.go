package interactor

import (
	"context"
	"fmt"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/log"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	reearth_log "github.com/reearth/reearthx/log"
	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/attribute"
)

type LogInteractor struct {
	logsGatewayRedis  gateway.LiveStore
	jobRepo           repo.Job
	permissionChecker gateway.PermissionChecker
	tail              *logTail[*log.Log]
}

func NewLogInteractor(lgRedis gateway.LiveStore, jobRepo repo.Job, permissionChecker gateway.PermissionChecker) interfaces.Log {
	li := &LogInteractor{
		logsGatewayRedis:  lgRedis,
		jobRepo:           jobRepo,
		permissionChecker: permissionChecker,
	}
	var read logTailReader[*log.Log]
	if lgRedis != nil {
		read = lgRedis.ReadLogsAfter
	}
	li.tail = newLogTail("log", jobRepo, subscription.NewLogManager(), read)
	return li
}

func (li *LogInteractor) checkPermission(ctx context.Context, action string, workspaceID ...accountsid.WorkspaceID) error {
	return checkPermission(ctx, li.permissionChecker, rbac.ResourceLog, action, workspaceID...)
}

func (li *LogInteractor) GetLogs(ctx context.Context, since time.Time, jobID id.JobID) (_ []*log.Log, err error) {
	ctx, span := otel.Tracer(tracerName).Start(ctx, "interactor.LogInteractor.GetLogs")
	span.SetAttributes(attribute.String("job.id", jobID.String()))
	defer func() {
		if err != nil {
			span.RecordError(err)
		}
		span.End()
	}()

	j, err := li.jobRepo.FindByID(ctx, jobID)
	if err != nil {
		return nil, err
	}
	var wsIDs []accountsid.WorkspaceID
	if j != nil {
		wsIDs = append(wsIDs, j.Workspace())
	}
	if err := li.checkPermission(ctx, rbac.ActionRead, wsIDs...); err != nil {
		return nil, err
	}

	ctx, cancel := context.WithTimeout(ctx, 30*time.Second)
	defer cancel()
	until := time.Now().UTC()
	if li.logsGatewayRedis == nil {
		reearth_log.Error("logsGatewayRedis is nil: unable to get logs from Redis")
		return nil, fmt.Errorf("logsGatewayRedis is nil: unable to get logs from Redis")
	}
	logs, err := li.logsGatewayRedis.GetLogs(ctx, since, until, jobID)
	if err != nil {
		return nil, fmt.Errorf("failed to get logs from Redis: %w", err)
	}
	return logs, nil
}

// GetLogsBatch batches GetLogs for a dataloader: one job lookup and one
// permission check per distinct workspace instead of one of each per job.
// Jobs in a workspace the caller can't see are simply omitted from the result.
func (li *LogInteractor) GetLogsBatch(ctx context.Context, since time.Time, jobIDs []id.JobID) (map[id.JobID][]*log.Log, error) {
	if len(jobIDs) == 0 {
		if err := li.checkPermission(ctx, rbac.ActionRead); err != nil {
			return nil, err
		}
		return map[id.JobID][]*log.Log{}, nil
	}

	jobs, err := li.jobRepo.FindByIDs(ctx, jobIDs)
	if err != nil {
		return nil, err
	}

	byWorkspace := map[accountsid.WorkspaceID][]id.JobID{}
	for _, j := range jobs {
		if j == nil { // some repo implementations pad not-found/unreadable entries with nil
			continue
		}
		byWorkspace[j.Workspace()] = append(byWorkspace[j.Workspace()], j.ID())
	}

	if li.logsGatewayRedis == nil {
		reearth_log.Error("logsGatewayRedis is nil: unable to get logs from Redis")
		return nil, fmt.Errorf("logsGatewayRedis is nil: unable to get logs from Redis")
	}

	ctx, cancel := context.WithTimeout(ctx, 30*time.Second)
	defer cancel()
	until := time.Now().UTC()

	allowed := make([]id.JobID, 0, len(jobs))
	for ws, jids := range byWorkspace {
		if err := li.checkPermission(ctx, rbac.ActionRead, ws); err != nil {
			continue // caller can't see this workspace; omit its jobs' logs
		}
		allowed = append(allowed, jids...)
	}

	result := make(map[id.JobID][]*log.Log, len(allowed))
	if br, ok := li.logsGatewayRedis.(gateway.LogsBatchReader); ok {
		if len(allowed) == 0 {
			return result, nil
		}
		batch, err := br.GetLogsBatch(ctx, since, until, allowed)
		if err != nil {
			return nil, fmt.Errorf("failed to get logs from live store: %w", err)
		}
		// Every allowed job gets an entry, matching the per-job path below.
		for _, jid := range allowed {
			result[jid] = batch[jid]
		}
		return result, nil
	}

	for _, jid := range allowed {
		logs, err := li.logsGatewayRedis.GetLogs(ctx, since, until, jid)
		if err != nil {
			return nil, fmt.Errorf("failed to get logs from Redis: %w", err)
		}
		result[jid] = logs
	}

	return result, nil
}

func (li *LogInteractor) Subscribe(ctx context.Context, jobID id.JobID) (chan *log.Log, error) {
	j, err := li.jobRepo.FindByID(ctx, jobID)
	if err != nil {
		return nil, err
	}
	var wsIDs []accountsid.WorkspaceID
	if j != nil {
		wsIDs = append(wsIDs, j.Workspace())
	}
	if err := li.checkPermission(ctx, rbac.ActionRead, wsIDs...); err != nil {
		return nil, err
	}

	if li.logsGatewayRedis == nil {
		return nil, fmt.Errorf("logsGatewayRedis is nil")
	}

	return li.tail.subscribe(ctx, jobID), nil
}

func (li *LogInteractor) Unsubscribe(jobID id.JobID, ch chan *log.Log) {
	li.tail.unsubscribe(jobID, ch)
}
