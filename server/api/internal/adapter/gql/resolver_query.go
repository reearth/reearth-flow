package gql

import (
	"context"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter/gql/gqlmodel"
	"github.com/reearth/reearth-flow/api/pkg/id"
)

type queryResolver struct{ *Resolver }

func (r *queryResolver) Assets(ctx context.Context, workspaceID gqlmodel.ID, keyword *string, sortType *gqlmodel.AssetSortType, pagination gqlmodel.PageBasedPagination) (*gqlmodel.AssetConnection, error) {
	return loaders(ctx).Asset.FindByWorkspace(ctx, workspaceID, keyword, gqlmodel.AssetSortTypeFrom(sortType), &pagination)
}

func (r *queryResolver) Me(ctx context.Context) (*gqlmodel.Me, error) {
	u := getUser(ctx)
	if u == nil {
		return nil, nil
	}
	return gqlmodel.ToMe(u), nil
}

func (r *queryResolver) Deployments(ctx context.Context, workspaceID gqlmodel.ID, keyword *string, pagination gqlmodel.PageBasedPagination) (*gqlmodel.DeploymentConnection, error) {
	return loaders(ctx).Deployment.FindByWorkspacePage(ctx, workspaceID, keyword, pagination)
}

func (r *queryResolver) DeploymentByVersion(ctx context.Context, input gqlmodel.GetByVersionInput) (*gqlmodel.Deployment, error) {
	return loaders(ctx).Deployment.FindByVersion(ctx, &input)
}

func (r *queryResolver) DeploymentHead(ctx context.Context, input gqlmodel.GetHeadInput) (*gqlmodel.Deployment, error) {
	return loaders(ctx).Deployment.FindHead(ctx, &input)
}

func (r *queryResolver) DeploymentVersions(ctx context.Context, workspaceID gqlmodel.ID, projectID *gqlmodel.ID) ([]*gqlmodel.Deployment, error) {
	return loaders(ctx).Deployment.FindVersions(ctx, workspaceID, projectID)
}

func (r *queryResolver) Job(ctx context.Context, id gqlmodel.ID) (*gqlmodel.Job, error) {
	return loaders(ctx).Job.FindByID(ctx, id)
}

// IntermediateDataView reads a view's recorded outcome without rendering. A
// client holds the view id from an earlier render and calls this to recover the
// view after a reload, or to check for one before offering to render. It
// resolves to null when no view exists.
func (r *queryResolver) IntermediateDataView(ctx context.Context, jobID gqlmodel.ID, fileID string, viewID gqlmodel.ID) (*gqlmodel.IntermediateDataView, error) {
	jid, err := id.JobIDFrom(string(jobID))
	if err != nil {
		return nil, err
	}

	view, err := usecases(ctx).IntermediateDataView.Get(ctx, jid, fileID, string(viewID))
	if err != nil {
		return nil, err
	}

	return gqlmodel.ToIntermediateDataView(view), nil
}

func (r *queryResolver) Jobs(ctx context.Context, workspaceID gqlmodel.ID, keyword *string, pagination gqlmodel.PageBasedPagination) (*gqlmodel.JobConnection, error) {
	return loaders(ctx).Job.FindByWorkspacePage(ctx, workspaceID, keyword, pagination)
}

func (r *queryResolver) RecentDebugRuns(ctx context.Context, projectID gqlmodel.ID) ([]*gqlmodel.Job, error) {
	return loaders(ctx).Job.FindRecentDebugRuns(ctx, projectID)
}

func (r *queryResolver) Node(ctx context.Context, i gqlmodel.ID, typeArg gqlmodel.NodeType) (gqlmodel.Node, error) {
	dataloaders := dataloaders(ctx)
	switch typeArg {
	case gqlmodel.NodeTypeAsset:
		result, err := dataloaders.Asset.Load(i)
		if result == nil {
			return nil, nil
		}
		return result, err
	case gqlmodel.NodeTypeProject:
		result, err := dataloaders.Project.Load(i)
		if result == nil {
			return nil, nil
		}
		return result, err
	case gqlmodel.NodeTypeWorkspace:
		result, err := dataloaders.Workspace.Load(i)
		if result == nil {
			return nil, nil
		}
		return result, err
	case gqlmodel.NodeTypeUser:
		result, err := dataloaders.User.Load(i)
		if result == nil {
			return nil, nil
		}
		return result, err
	}
	return nil, nil
}

func (r *queryResolver) Nodes(ctx context.Context, ids []gqlmodel.ID, typeArg gqlmodel.NodeType) ([]gqlmodel.Node, error) {
	dataloaders := dataloaders(ctx)
	switch typeArg {
	case gqlmodel.NodeTypeAsset:
		data, err := dataloaders.Asset.LoadAll(ids)
		if len(err) > 0 && err[0] != nil {
			return nil, err[0]
		}
		nodes := make([]gqlmodel.Node, len(data))
		for i := range data {
			nodes[i] = data[i]
		}
		return nodes, nil
	case gqlmodel.NodeTypeProject:
		data, err := dataloaders.Project.LoadAll(ids)
		if len(err) > 0 && err[0] != nil {
			return nil, err[0]
		}
		nodes := make([]gqlmodel.Node, len(data))
		for i := range data {
			nodes[i] = data[i]
		}
		return nodes, nil
	case gqlmodel.NodeTypeWorkspace:
		data, err := dataloaders.Workspace.LoadAll(ids)
		if len(err) > 0 && err[0] != nil {
			return nil, err[0]
		}
		nodes := make([]gqlmodel.Node, len(data))
		for i := range data {
			nodes[i] = data[i]
		}
		return nodes, nil
	case gqlmodel.NodeTypeUser:
		data, err := dataloaders.User.LoadAll(ids)
		if len(err) > 0 && err[0] != nil {
			return nil, err[0]
		}
		nodes := make([]gqlmodel.Node, len(data))
		for i := range data {
			nodes[i] = data[i]
		}
		return nodes, nil
	default:
		return nil, nil
	}
}

func (r *queryResolver) Projects(ctx context.Context, workspaceID gqlmodel.ID, includeArchived *bool, keyword *string, createdBy []gqlmodel.ID, pagination gqlmodel.PageBasedPagination) (*gqlmodel.ProjectConnection, error) {
	return loaders(ctx).Project.FindByWorkspacePage(ctx, workspaceID, keyword, includeArchived, createdBy, pagination)
}

func (r *queryResolver) CheckProjectAlias(ctx context.Context, workspaceID gqlmodel.ID, alias string, projectID *gqlmodel.ID) (*gqlmodel.ProjectAliasAvailability, error) {
	wid, err := gqlmodel.ToID[accountsid.Workspace](workspaceID)
	if err != nil {
		return nil, err
	}
	var pid *id.ProjectID
	if projectID != nil {
		p, err := gqlmodel.ToID[id.Project](*projectID)
		if err != nil {
			return nil, err
		}
		pid = &p
	}

	available, err := usecases(ctx).Project.CheckAlias(ctx, wid, alias, pid)
	if err != nil {
		return nil, err
	}
	return &gqlmodel.ProjectAliasAvailability{Alias: alias, Available: available}, nil
}

func (r *queryResolver) WorkspacePolicy(ctx context.Context, workspaceID gqlmodel.ID) (*gqlmodel.WorkspacePolicy, error) {
	wid, err := gqlmodel.ToID[accountsid.Workspace](workspaceID)
	if err != nil {
		return nil, err
	}

	canCreatePrivate, err := usecases(ctx).Project.CanCreatePrivate(ctx, wid)
	if err != nil {
		return nil, err
	}
	canScheduleHourly, err := usecases(ctx).Project.CanScheduleHourly(ctx, wid)
	if err != nil {
		return nil, err
	}
	return &gqlmodel.WorkspacePolicy{
		WorkspaceID:             workspaceID,
		CanCreatePrivateProject: canCreatePrivate,
		CanScheduleHourly:       canScheduleHourly,
	}, nil
}

func (r *queryResolver) SearchUser(ctx context.Context, nameOrEmail string) (*gqlmodel.User, error) {
	return loaders(ctx).User.SearchUser(ctx, nameOrEmail)
}

func (r *queryResolver) Triggers(ctx context.Context, workspaceID gqlmodel.ID, keyword *string, pagination gqlmodel.PageBasedPagination) (*gqlmodel.TriggerConnection, error) {
	return loaders(ctx).Trigger.FindByWorkspacePage(ctx, workspaceID, keyword, pagination)
}

func (r *queryResolver) Parameters(ctx context.Context, projectID gqlmodel.ID) ([]*gqlmodel.Parameter, error) {
	return loaders(ctx).Parameter.FindByProject(ctx, projectID)
}

func (r *queryResolver) WorkerConfig(ctx context.Context) (*gqlmodel.WorkerConfig, error) {
	cfg, err := usecases(ctx).WorkerConfig.Fetch(ctx)
	if err != nil {
		return nil, err
	}
	return gqlmodel.ToWorkerConfig(cfg), nil
}
