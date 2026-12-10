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
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
	reearth_log "github.com/reearth/reearthx/log"
)

type UserFacingLogInteractor struct {
	logsGatewayRedis  gateway.LiveStore
	jobRepo           repo.Job
	permissionChecker gateway.PermissionChecker
	tail              *logTail[*userfacinglog.UserFacingLog]
}

func NewUserFacingLogInteractor(lgRedis gateway.LiveStore, jobRepo repo.Job, permissionChecker gateway.PermissionChecker) interfaces.UserFacingLog {
	li := &UserFacingLogInteractor{
		logsGatewayRedis:  lgRedis,
		jobRepo:           jobRepo,
		permissionChecker: permissionChecker,
	}
	var read logTailReader[*userfacinglog.UserFacingLog]
	if lgRedis != nil {
		read = lgRedis.ReadUserFacingLogsAfter
	}
	li.tail = newLogTail("userfacinglog", jobRepo, subscription.NewUserFacingLogManager(), read)
	return li
}

func (li *UserFacingLogInteractor) checkPermission(ctx context.Context, action string, workspaceID ...accountsid.WorkspaceID) error {
	return checkPermission(ctx, li.permissionChecker, rbac.ResourceLog, action, workspaceID...)
}

func (li *UserFacingLogInteractor) GetUserFacingLogs(ctx context.Context, since time.Time, jobID id.JobID) ([]*userfacinglog.UserFacingLog, error) {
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
		reearth_log.Error("logsGatewayRedis is nil: unable to get user-facing logs from Redis")
		return nil, fmt.Errorf("logsGatewayRedis is nil: unable to get user-facing logs from Redis")
	}
	logs, err := li.logsGatewayRedis.GetUserFacingLogs(ctx, since, until, jobID)
	if err != nil {
		return nil, fmt.Errorf("failed to get user-facing logs from Redis: %w", err)
	}
	return logs, nil
}

func (li *UserFacingLogInteractor) Subscribe(ctx context.Context, jobID id.JobID) (chan *userfacinglog.UserFacingLog, error) {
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

func (li *UserFacingLogInteractor) Unsubscribe(jobID id.JobID, ch chan *userfacinglog.UserFacingLog) {
	li.tail.unsubscribe(jobID, ch)
}
