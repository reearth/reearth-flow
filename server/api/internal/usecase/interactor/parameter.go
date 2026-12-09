package interactor

import (
	"context"
	"errors"
	"fmt"
	"sort"
	"strings"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"

	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/project"
	"github.com/reearth/reearthx/rerror"
	"github.com/reearth/reearthx/usecasex"
)

type Parameter struct {
	paramRepo         repo.Parameter
	projectRepo       repo.Project
	transaction       usecasex.Transactor
	permissionChecker gateway.PermissionChecker
}

func NewParameter(r *repo.Container, permissionChecker gateway.PermissionChecker) interfaces.Parameter {
	return &Parameter{
		paramRepo:         r.Parameter,
		projectRepo:       r.Project,
		transaction:       r.Transaction,
		permissionChecker: permissionChecker,
	}
}

func (i *Parameter) checkPermission(ctx context.Context, action string, workspaceID ...accountsid.WorkspaceID) error {
	return checkPermission(ctx, i.permissionChecker, rbac.ResourceParameter, action, workspaceID...)
}

// recordEdit makes the caller the project's last editor, as a variable is part
// of the workflow.
func (i *Parameter) recordEdit(ctx context.Context, pid id.ProjectID) error {
	return i.projectRepo.RecordEdit(ctx, pid, time.Now(), callerID(ctx))
}

func (i *Parameter) DeclareParameter(ctx context.Context, param interfaces.DeclareParameterParam) (*parameter.Parameter, error) {
	return i.declareParameter(ctx, param, false)
}

// The write helpers below take batch when UpdateParameters calls them: it
// checks the names and records the project's edit once for the whole batch.
func (i *Parameter) declareParameter(ctx context.Context, param interfaces.DeclareParameterParam, batch bool) (*parameter.Parameter, error) {
	proj, err := i.projectRepo.FindByID(ctx, param.ProjectID)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	var p *parameter.Parameter
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		// Check if project exists
		proj, err := i.projectRepo.FindByID(ctx, param.ProjectID)
		if err != nil {
			return err
		}
		if proj == nil {
			return rerror.ErrNotFound
		}

		params, err := i.paramRepo.FindByProject(ctx, param.ProjectID)
		if err != nil {
			return err
		}
		if !batch {
			names := []string{param.Name}
			if params != nil {
				for _, p := range *params {
					names = append(names, p.Name())
				}
			}
			if err := ensureUniqueNames(names); err != nil {
				return err
			}
		}

		// Get next index if not specified
		var index int
		if param.Index == nil {
			if params != nil {
				index = params.MaxIndex() + 1
			}
		} else {
			index = *param.Index
		}

		// Create parameter
		p, err = parameter.New().
			ProjectID(param.ProjectID).
			Name(param.Name).
			Type(param.Type).
			Required(param.Required).
			Public(param.Public).
			DefaultValue(param.DefaultValue).
			Config(param.Config).
			Index(index).
			Build()
		if err != nil {
			return err
		}

		if err := i.paramRepo.Save(ctx, p); err != nil {
			return err
		}
		if batch {
			return nil
		}
		return i.recordEdit(ctx, param.ProjectID)
	}); err != nil {
		return nil, err
	}
	return p, nil
}

func (i *Parameter) UpdateParameters(ctx context.Context, param interfaces.UpdateParametersParam) (*parameter.ParameterList, error) {
	proj, err := i.projectRepo.FindByID(ctx, param.ProjectID)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	// One transaction, so a failing step rolls back the earlier ones and every
	// saved batch is recorded as an edit.
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		existing, err := i.paramRepo.FindByProject(ctx, param.ProjectID)
		if err != nil {
			return err
		}
		inProject := func(pid id.ParameterID) bool {
			return existing != nil && existing.FindByID(pid) != nil
		}
		for _, u := range param.Updates {
			if !inProject(u.ParamID) {
				return rerror.ErrNotFound
			}
		}
		for _, pid := range param.Deletes {
			if !inProject(pid) {
				return rerror.ErrNotFound
			}
		}
		if err := ensureUniqueNames(namesAfterUpdate(existing, param)); err != nil {
			return err
		}

		if len(param.Deletes) > 0 {
			if _, err := i.removeParameters(ctx, param.Deletes, true); err != nil {
				return err
			}
		}

		for _, createParam := range param.Creates {
			createParam.ProjectID = param.ProjectID
			if _, err := i.declareParameter(ctx, createParam, true); err != nil {
				return err
			}
		}

		for _, updateParam := range param.Updates {
			if _, err := i.updateParameter(ctx, updateParam, true); err != nil {
				return err
			}
		}

		for _, reorderParam := range param.Reorders {
			reorderParam.ProjectID = param.ProjectID
			if _, err := i.updateParameterOrder(ctx, reorderParam, true); err != nil {
				return err
			}
		}

		if len(param.Deletes)+len(param.Creates)+len(param.Updates)+len(param.Reorders) == 0 {
			return nil
		}
		return i.recordEdit(ctx, param.ProjectID)
	}); err != nil {
		return nil, err
	}

	return i.paramRepo.FindByProject(ctx, param.ProjectID)
}

func (i *Parameter) Fetch(ctx context.Context, ids id.ParameterIDList) (*parameter.ParameterList, error) {
	params, err := i.paramRepo.FindByIDs(ctx, ids)
	if err != nil {
		return nil, err
	}

	if params == nil || len(*params) == 0 {
		if err := i.checkPermission(ctx, rbac.ActionRead); err != nil {
			return nil, err
		}
		return parameter.NewParameterList(make([]*parameter.Parameter, len(ids))), nil
	}

	// A batch can span several projects, and each project can belong to a
	// different workspace, so checking only the first parameter's project -
	// the "single-workspace batch assumption" this replaces - would let it
	// authorize parameters from other, unrelated workspaces riding along in
	// the same batch. Instead, resolve every distinct project the batch
	// touches, check permission once per distinct workspace among them, and
	// omit parameters whose workspace fails the check, the same way
	// FetchByProjects already omits projects the caller can't see.
	projectIDs := make([]id.ProjectID, 0, len(*params))
	seenProject := map[id.ProjectID]struct{}{}
	for _, p := range *params {
		if _, ok := seenProject[p.ProjectID()]; !ok {
			seenProject[p.ProjectID()] = struct{}{}
			projectIDs = append(projectIDs, p.ProjectID())
		}
	}

	projects, err := i.projectRepo.FindByIDs(ctx, projectIDs)
	if err != nil {
		return nil, err
	}
	workspaceOf := make(map[id.ProjectID]accountsid.WorkspaceID, len(projects))
	for _, proj := range projects {
		if proj != nil {
			workspaceOf[proj.ID()] = proj.Workspace()
		}
	}

	verdicts := map[accountsid.WorkspaceID]bool{}
	allowed := make([]*parameter.Parameter, 0, len(*params))
	for _, p := range *params {
		ws, known := workspaceOf[p.ProjectID()]
		if !known {
			continue // project no longer exists; omit its parameter
		}
		permitted, checked := verdicts[ws]
		if !checked {
			err := i.checkPermission(ctx, rbac.ActionRead, ws)
			if err != nil && !errors.Is(err, interfaces.ErrOperationDenied) {
				return nil, err
			}
			permitted = err == nil
			verdicts[ws] = permitted
		}
		if permitted {
			allowed = append(allowed, p)
		}
	}

	// ParameterLoader is a positional dataloader: it must get back one slot
	// per requested id, in request order, nil for denied/missing/compacted
	// entries - not just the allowed ones in whatever order the repo and the
	// loop above happened to produce (that would make the loader attribute a
	// found parameter to the wrong requested id).
	aligned := alignToRequestedIDs(ids, allowed, nil, (*parameter.Parameter).ID)

	return parameter.NewParameterList(aligned), nil
}

func (i *Parameter) FetchByProject(ctx context.Context, pid id.ProjectID) (*parameter.ParameterList, error) {
	proj, err := i.projectRepo.FindByID(ctx, pid)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionRead, proj.Workspace()); err != nil {
		return nil, err
	}

	params, err := i.paramRepo.FindByProject(ctx, pid)
	return params, err
}

// FetchViewableByProject is FetchByProject for anyone who may see the project,
// member or not. A public project can be seen outside its workspace, so its
// private variables keep their definition but never their value, for members
// as well, the same as a shared project. Only a private project, which only
// members can see, keeps every value.
func (i *Parameter) FetchViewableByProject(ctx context.Context, pid id.ProjectID) (*parameter.ParameterList, error) {
	proj, err := i.projectRepo.FindByID(ctx, pid)
	if err != nil {
		return nil, err
	}
	if _, err := viewableProject(ctx, i.permissionChecker, proj); err != nil {
		return nil, err
	}

	params, err := i.paramRepo.FindByProject(ctx, pid)
	if err != nil {
		return nil, err
	}
	// Fail closed: withhold unless the project is known to be private.
	withhold := proj.Visibility() != project.VisibilityPrivate
	res := make([]*parameter.Parameter, 0, params.Len())
	if params != nil {
		for _, p := range *params {
			if p == nil {
				continue
			}
			if withhold && !p.Public() {
				p = p.WithoutValue()
			}
			res = append(res, p)
		}
	}
	// Non-nil even when empty, and in canvas order whatever the repo returned.
	l := parameter.NewParameterList(res)
	l.Sort()
	return l, nil
}

// FetchByProjects batches FetchByProject for a dataloader: one project lookup and
// one permission check per distinct workspace instead of one of each per project.
// Projects in a workspace the caller can't see are simply omitted from the result.
func (i *Parameter) FetchByProjects(ctx context.Context, ids []id.ProjectID) (map[id.ProjectID]*parameter.ParameterList, error) {
	if len(ids) == 0 {
		if err := i.checkPermission(ctx, rbac.ActionRead); err != nil {
			return nil, err
		}
		return map[id.ProjectID]*parameter.ParameterList{}, nil
	}

	projects, err := i.projectRepo.FindByIDs(ctx, ids)
	if err != nil {
		return nil, err
	}

	byWorkspace := map[accountsid.WorkspaceID][]id.ProjectID{}
	for _, p := range projects {
		if p == nil { // some repo implementations pad not-found/unreadable entries with nil
			continue
		}
		byWorkspace[p.Workspace()] = append(byWorkspace[p.Workspace()], p.ID())
	}

	result := make(map[id.ProjectID]*parameter.ParameterList, len(projects))
	for ws, pids := range byWorkspace {
		if err := i.checkPermission(ctx, rbac.ActionRead, ws); err != nil {
			continue // caller can't see this workspace; omit its projects' parameters
		}
		for _, pid := range pids {
			params, err := i.paramRepo.FindByProject(ctx, pid)
			if err != nil {
				return nil, err
			}
			result[pid] = params
		}
	}

	return result, nil
}

func (i *Parameter) RemoveParameter(ctx context.Context, pid id.ParameterID) (id.ParameterID, error) {
	// Use the batch delete method for consistency
	removedIDs, err := i.RemoveParameters(ctx, id.ParameterIDList{pid})
	if err != nil {
		return pid, err
	}
	if len(removedIDs) == 0 {
		return pid, rerror.ErrNotFound
	}
	return removedIDs[0], nil
}

func (i *Parameter) RemoveParameters(ctx context.Context, pids id.ParameterIDList) (id.ParameterIDList, error) {
	return i.removeParameters(ctx, pids, false)
}

func (i *Parameter) removeParameters(ctx context.Context, pids id.ParameterIDList, batch bool) (id.ParameterIDList, error) {
	if len(pids) == 0 {
		if err := i.checkPermission(ctx, rbac.ActionAny); err != nil {
			return nil, err
		}
		return id.ParameterIDList{}, nil
	}

	preParams, err := i.paramRepo.FindByIDs(ctx, pids)
	if err != nil {
		return nil, err
	}
	if preParams == nil || len(*preParams) == 0 {
		return nil, rerror.ErrNotFound
	}
	// single-workspace batch assumption
	proj, err := i.projectRepo.FindByID(ctx, (*preParams)[0].ProjectID())
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		// Fetch all parameters to be deleted to validate they exist and get project info
		paramsToDelete, err := i.paramRepo.FindByIDs(ctx, pids)
		if err != nil {
			return err
		}
		if paramsToDelete == nil || len(*paramsToDelete) == 0 {
			return rerror.ErrNotFound
		}

		// Validate all parameters belong to the same project
		var projectID id.ProjectID
		deleteIndexes := make(map[int]bool)
		for i, param := range *paramsToDelete {
			if i == 0 {
				projectID = param.ProjectID()
			} else if param.ProjectID() != projectID {
				return rerror.ErrNotFound
			}
			deleteIndexes[param.Index()] = true
		}

		// Remove all specified parameters
		if err := i.paramRepo.RemoveAll(ctx, pids); err != nil {
			return err
		}

		// Fetch remaining parameters for the project to recalculate indexes
		remainingParams, err := i.paramRepo.FindByProject(ctx, projectID)
		if err != nil {
			return err
		}

		// Recalculate indexes for remaining parameters
		if remainingParams != nil && len(*remainingParams) > 0 {
			// Sort remaining parameters by current index
			sortedParams := make([]*parameter.Parameter, len(*remainingParams))
			copy(sortedParams, *remainingParams)

			// Sort remaining parameters by current index using sort.Slice
			sort.Slice(sortedParams, func(i, j int) bool {
				return sortedParams[i].Index() < sortedParams[j].Index()
			})

			// Reassign sequential indexes starting from 0
			for newIndex, param := range sortedParams {
				if param.Index() != newIndex {
					param.SetIndex(newIndex)
					if err := i.paramRepo.Save(ctx, param); err != nil {
						return err
					}
				}
			}
		}

		if batch {
			return nil
		}
		return i.recordEdit(ctx, projectID)
	}); err != nil {
		return nil, err
	}
	return pids, nil
}

func (i *Parameter) UpdateParameterOrder(ctx context.Context, param interfaces.UpdateParameterOrderParam) (*parameter.ParameterList, error) {
	return i.updateParameterOrder(ctx, param, false)
}

func (i *Parameter) updateParameterOrder(ctx context.Context, param interfaces.UpdateParameterOrderParam, batch bool) (*parameter.ParameterList, error) {
	proj, err := i.projectRepo.FindByID(ctx, param.ProjectID)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	var params *parameter.ParameterList
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		var err error
		params, err = i.paramRepo.FindByProject(ctx, param.ProjectID)
		if err != nil {
			return err
		}
		if params == nil {
			return rerror.ErrNotFound
		}

		targetParam := params.FindByID(param.ParamID)
		if targetParam == nil {
			return rerror.ErrNotFound
		}

		// Update indices
		currentIndex := targetParam.Index()
		newIndex := param.NewIndex

		// Reorder parameters
		for _, p := range *params {
			switch {
			case p.ID() == param.ParamID:
				p.SetIndex(newIndex)
			case currentIndex < newIndex && p.Index() > currentIndex && p.Index() <= newIndex:
				p.SetIndex(p.Index() - 1)
			case currentIndex > newIndex && p.Index() >= newIndex && p.Index() < currentIndex:
				p.SetIndex(p.Index() + 1)
			}

			if err := i.paramRepo.Save(ctx, p); err != nil {
				return err
			}
		}

		if batch {
			return nil
		}
		return i.recordEdit(ctx, param.ProjectID)
	}); err != nil {
		return nil, err
	}
	return params, nil
}

func (i *Parameter) UpdateParameter(ctx context.Context, param interfaces.UpdateParameterParam) (*parameter.Parameter, error) {
	return i.updateParameter(ctx, param, false)
}

func (i *Parameter) updateParameter(ctx context.Context, param interfaces.UpdateParameterParam, batch bool) (*parameter.Parameter, error) {
	target, err := i.paramRepo.FindByID(ctx, param.ParamID)
	if err != nil {
		return nil, err
	}
	if target == nil {
		return nil, rerror.ErrNotFound
	}
	proj, err := i.projectRepo.FindByID(ctx, target.ProjectID())
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	var p *parameter.Parameter
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		var err error
		p, err = i.paramRepo.FindByID(ctx, param.ParamID)
		if err != nil {
			return err
		}
		if p == nil {
			return rerror.ErrNotFound
		}

		if !batch && p.Name() != param.NameValue {
			params, err := i.paramRepo.FindByProject(ctx, p.ProjectID())
			if err != nil {
				return err
			}
			names := []string{param.NameValue}
			if params != nil {
				for _, other := range *params {
					if other.ID() != p.ID() {
						names = append(names, other.Name())
					}
				}
			}
			if err := ensureUniqueNames(names); err != nil {
				return err
			}
		}

		p.SetDefaultValue(param.DefaultValue)
		p.SetName(param.NameValue)
		p.SetType(param.TypeValue)
		p.SetRequired(param.RequiredValue)
		p.SetPublic(param.PublicValue)
		p.SetConfig(param.Config)

		if err := i.paramRepo.Save(ctx, p); err != nil {
			return err
		}
		if batch {
			return nil
		}
		return i.recordEdit(ctx, p.ProjectID())
	}); err != nil {
		return nil, err
	}
	return p, nil
}

func namesAfterUpdate(existing *parameter.ParameterList, param interfaces.UpdateParametersParam) []string {
	deleted := make(map[id.ParameterID]struct{}, len(param.Deletes))
	for _, pid := range param.Deletes {
		deleted[pid] = struct{}{}
	}
	renamed := make(map[id.ParameterID]string, len(param.Updates))
	for _, u := range param.Updates {
		renamed[u.ParamID] = u.NameValue
	}

	names := make([]string, 0, len(param.Creates))
	if existing != nil {
		for _, p := range *existing {
			if _, ok := deleted[p.ID()]; ok {
				continue
			}
			if name, ok := renamed[p.ID()]; ok {
				names = append(names, name)
				continue
			}
			names = append(names, p.Name())
		}
	}
	for _, c := range param.Creates {
		names = append(names, c.Name)
	}
	return names
}

func ensureUniqueNames(names []string) error {
	seen := make(map[string]struct{}, len(names))
	dup := map[string]struct{}{}
	for _, n := range names {
		if _, ok := seen[n]; ok {
			dup[n] = struct{}{}
		}
		seen[n] = struct{}{}
	}
	if len(dup) == 0 {
		return nil
	}
	out := make([]string, 0, len(dup))
	for n := range dup {
		out = append(out, n)
	}
	sort.Strings(out)
	return fmt.Errorf("%w: %s", interfaces.ErrDuplicateParameterName, strings.Join(out, ", "))
}
