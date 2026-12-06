package gql

import (
	"context"
	"time"

	"github.com/reearth/reearth-flow/api/internal/adapter/gql/gqlmodel"
	"github.com/reearth/reearth-flow/api/pkg/id"
)

type jobResolver struct{ *Resolver }

func (r *jobResolver) Deployment(ctx context.Context, obj *gqlmodel.Job) (*gqlmodel.Deployment, error) {
	if obj.DeploymentID == nil {
		return nil, nil
	}
	return dataloaders(ctx).Deployment.Load(*obj.DeploymentID)
}

func (r *jobResolver) Trigger(ctx context.Context, obj *gqlmodel.Job) (*gqlmodel.Trigger, error) {
	if obj.TriggerID == nil {
		return nil, nil
	}
	return dataloaders(ctx).Trigger.Load(*obj.TriggerID)
}

func (r *jobResolver) Workspace(ctx context.Context, obj *gqlmodel.Job) (*gqlmodel.Workspace, error) {
	return dataloaders(ctx).Workspace.Load(obj.WorkspaceID)
}

func (r *jobResolver) Logs(ctx context.Context, obj *gqlmodel.Job, since time.Time) ([]*gqlmodel.Log, error) {
	return dataloaders(ctx).LogsByJob.Load(LogsBatchKey(obj.ID, since))
}

// Durable store only: never written to the live store (see loader_diagnostic.go).
func (r *jobResolver) FailedNodes(ctx context.Context, obj *gqlmodel.Job) ([]*gqlmodel.Diagnostic, error) {
	return loaders(ctx).Diagnostic.GetFailedNodes(ctx, obj.ID)
}

func (r *jobResolver) DroppedEventCount(ctx context.Context, obj *gqlmodel.Job) (*int, error) {
	return loaders(ctx).Diagnostic.GetDroppedEventCount(ctx, obj.ID)
}

func (r *jobResolver) NodeDiagnostics(ctx context.Context, obj *gqlmodel.Job, nodeID string) ([]*gqlmodel.Diagnostic, error) {
	return loaders(ctx).Diagnostic.GetNodeDiagnostics(ctx, obj.ID, nodeID)
}

func (r *jobResolver) Workflow(ctx context.Context, obj *gqlmodel.Job) (gqlmodel.JSON, error) {
	jid, err := id.JobIDFrom(string(obj.ID))
	if err != nil {
		return nil, err
	}
	wf, err := usecases(ctx).Job.FindWorkflow(ctx, jid)
	if err != nil || wf == nil {
		return nil, err
	}
	return gqlmodel.JSON(wf), nil
}
