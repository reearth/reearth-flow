package interactor

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"time"

	gqlworkspace "github.com/reearth/reearth-accounts/server/pkg/gqlclient/workspace"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/project"
	ws "github.com/reearth/reearth-flow/api/pkg/websocket"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
	"github.com/reearth/reearthx/usecasex"
	"go.opentelemetry.io/otel"
	"go.opentelemetry.io/otel/attribute"
	"golang.org/x/sync/errgroup"
)

type Project struct {
	assetRepo         repo.Asset
	workflowRepo      repo.Workflow
	projectRepo       repo.Project
	jobRepo           repo.Job
	workerConfigRepo  repo.WorkerConfig
	workspaceRepo     gqlworkspace.WorkspaceRepo
	transaction       usecasex.Transactor
	file              gateway.File
	batch             gateway.Batch
	cloudRunWorker    gateway.CloudRunWorker
	websocket         interfaces.WebsocketClient
	job               interfaces.Job
	permissionChecker gateway.PermissionChecker
	policyChecker     gateway.PolicyChecker
	planLimits        planLimits
	// lockSignalBackoff spaces the retries of signalProjectLock.
	lockSignalBackoff time.Duration
}

func NewProject(r *repo.Container, gr *gateway.Container, jobUsecase interfaces.Job, permissionChecker gateway.PermissionChecker, workspaceRepo gqlworkspace.WorkspaceRepo, websocket interfaces.WebsocketClient) interfaces.Project {
	return &Project{
		assetRepo:         r.Asset,
		workflowRepo:      r.Workflow,
		projectRepo:       r.Project,
		jobRepo:           r.Job,
		workerConfigRepo:  r.WorkerConfig,
		workspaceRepo:     workspaceRepo,
		transaction:       r.Transaction,
		file:              gr.File,
		batch:             gr.Batch,
		cloudRunWorker:    gr.CloudRunWorker,
		websocket:         websocket,
		job:               jobUsecase,
		permissionChecker: permissionChecker,
		policyChecker:     gr.PolicyChecker,
		planLimits:        newPlanLimits(r, gr, jobUsecase),
		lockSignalBackoff: 200 * time.Millisecond,
	}
}

func (i *Project) checkPermission(ctx context.Context, action string, workspaceID ...accountsid.WorkspaceID) error {
	return checkPermission(ctx, i.permissionChecker, rbac.ResourceProject, action, workspaceID...)
}

func (i *Project) Fetch(ctx context.Context, ids []id.ProjectID) ([]*project.Project, error) {
	got, err := i.projectRepo.FindByIDs(ctx, ids)
	if err != nil {
		return nil, err
	}
	projects := alignToRequestedIDs(ids, got, nil, (*project.Project).ID)

	if err := authorizeFetchByWorkspace(ctx, i.checkPermission, rbac.ActionList, projects, nil, (*project.Project).Workspace); err != nil {
		return nil, err
	}

	return projects, nil
}

func (i *Project) FindByWorkspace(ctx context.Context, id accountsid.WorkspaceID, pagination *interfaces.PaginationParam, keyword *string, includeArchived *bool, createdBy accountsid.UserIDList) ([]*project.Project, *interfaces.PageBasedInfo, error) {
	if err := i.checkPermission(ctx, rbac.ActionList, id); err != nil {
		return nil, nil, err
	}

	return i.projectRepo.FindByWorkspace(ctx, id, pagination, keyword, includeArchived, createdBy)
}

func (i *Project) FindViewable(ctx context.Context, pid id.ProjectID) (*project.Project, error) {
	p, err := i.projectRepo.FindByID(ctx, pid)
	if err != nil {
		return nil, err
	}
	return i.viewable(ctx, p)
}

func (i *Project) FindViewableByAlias(ctx context.Context, wid accountsid.WorkspaceID, alias string) (*project.Project, error) {
	p, err := i.projectRepo.FindByAlias(ctx, wid, alias)
	if err != nil {
		return nil, err
	}
	return i.viewable(ctx, p)
}

func (i *Project) Search(ctx context.Context, p interfaces.ProjectSearchParam) ([]*project.Project, *interfaces.PageBasedInfo, error) {
	p.Page, p.PageSize = interfaces.NormalizePage(p.Page, p.PageSize)

	if p.Workspaces != nil {
		members, err := i.memberWorkspaces(ctx, p.Workspaces)
		if err != nil {
			return nil, nil, err
		}
		if len(members) == 0 {
			return nil, interfaces.NewPageBasedInfo(0, p.Page, p.PageSize), nil
		}
		p.Workspaces = members
		return i.projectRepo.Search(ctx, p)
	}

	if p.Workspace != nil {
		member, err := i.isMember(ctx, *p.Workspace)
		if err != nil {
			return nil, nil, err
		}
		if member {
			return i.projectRepo.Search(ctx, p)
		}
	}

	public := project.VisibilityPublic
	if p.Visibility != nil && *p.Visibility != public {
		return nil, interfaces.NewPageBasedInfo(0, p.Page, p.PageSize), nil
	}
	p.Visibility = &public
	p.IncludeArchived = false
	return i.projectRepo.Search(ctx, p)
}

// viewable returns p if the caller may see it, and rerror.ErrNotFound if not.
func (i *Project) viewable(ctx context.Context, p *project.Project) (*project.Project, error) {
	return viewableProject(ctx, i.permissionChecker, p)
}

func (i *Project) isMember(ctx context.Context, wid accountsid.WorkspaceID) (bool, error) {
	return isWorkspaceMember(ctx, i.permissionChecker, wid)
}

// viewableProject returns p if the caller may see it, and rerror.ErrNotFound
// if not: anyone sees an open project, only members see the rest. Every
// interactor that hands out project data uses it, so they agree on who sees
// what.
func viewableProject(ctx context.Context, pc gateway.PermissionChecker, p *project.Project) (*project.Project, error) {
	if p == nil {
		return nil, rerror.ErrNotFound
	}
	if isOpen(p) {
		return p, nil
	}
	member, err := isWorkspaceMember(ctx, pc, p.Workspace())
	if err != nil {
		return nil, err
	}
	if !member {
		return nil, rerror.ErrNotFound
	}
	return p, nil
}

// isWorkspaceMember reports whether the caller may list the workspace's
// projects, which every workspace role may. A caller with no user is never a
// member. Only a denial means no; other errors are returned.
func isWorkspaceMember(ctx context.Context, pc gateway.PermissionChecker, wid accountsid.WorkspaceID) (bool, error) {
	if adapter.User(ctx) == nil {
		return false, nil
	}
	err := checkPermission(ctx, pc, rbac.ResourceProject, rbac.ActionList, wid)
	if errors.Is(err, interfaces.ErrOperationDenied) {
		return false, nil
	}
	return err == nil, err
}

// maxConcurrentMemberChecks bounds concurrent permission checks in memberWorkspaces.
const maxConcurrentMemberChecks = 8

// memberWorkspaces returns the distinct workspaces in wids the caller is a member of.
func (i *Project) memberWorkspaces(ctx context.Context, wids accountsid.WorkspaceIDList) (accountsid.WorkspaceIDList, error) {
	seen := make(map[accountsid.WorkspaceID]struct{}, len(wids))
	uniq := slices.DeleteFunc(slices.Clone(wids), func(w accountsid.WorkspaceID) bool {
		if _, ok := seen[w]; ok {
			return true
		}
		seen[w] = struct{}{}
		return false
	})

	member := make([]bool, len(uniq))
	g, gctx := errgroup.WithContext(ctx)
	g.SetLimit(maxConcurrentMemberChecks)
	for idx, wid := range uniq {
		g.Go(func() error {
			ok, err := i.isMember(gctx, wid)
			member[idx] = ok
			return err
		})
	}
	if err := g.Wait(); err != nil {
		return nil, err
	}

	res := make(accountsid.WorkspaceIDList, 0, len(uniq))
	for idx, wid := range uniq {
		if member[idx] {
			res = append(res, wid)
		}
	}
	return res, nil
}

// isOpen reports whether anyone may see p: it is public and not archived.
func isOpen(p *project.Project) bool {
	return p.Visibility() == project.VisibilityPublic && !p.IsArchived()
}

func (i *Project) Create(ctx context.Context, p interfaces.CreateProjectParam) (_ *project.Project, err error) {
	if err := i.checkPermission(ctx, rbac.ActionCreate, p.WorkspaceID); err != nil {
		return nil, err
	}
	if err := i.ensureVisibilityAllowed(ctx, p.WorkspaceID, p.Visibility); err != nil {
		return nil, err
	}

	var proj *project.Project
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		if _, err := i.workspaceRepo.FindByID(ctx, p.WorkspaceID.String()); err != nil {
			return err
		}

		// New projects are public unless the caller says otherwise.
		uid := callerID(ctx)
		pb := project.New().
			NewID().
			Workspace(p.WorkspaceID).
			Visibility(project.VisibilityPublic).
			CreatedBy(uid).
			UpdatedBy(uid)
		if p.Name != nil {
			pb = pb.Name(*p.Name)
		}
		if p.Description != nil {
			pb = pb.Description(*p.Description)
		}
		if p.Archived != nil {
			pb = pb.IsArchived(*p.Archived)
		}

		var err error
		proj, err = pb.Build()
		if err != nil {
			return err
		}

		if err := applyProjectMetadata(proj, projectMetadataParam{
			Alias:      p.Alias,
			Visibility: p.Visibility,
			Readme:     p.Readme,
			License:    p.License,
			Topics:     p.Topics,
		}); err != nil {
			return err
		}
		if p.Alias != nil {
			if err := i.ensureAliasAvailable(ctx, proj); err != nil {
				return err
			}
		}

		return i.projectRepo.Save(ctx, proj)
	}); err != nil {
		return nil, err
	}
	return proj, nil
}

func (i *Project) Update(ctx context.Context, p interfaces.UpdateProjectParam) (_ *project.Project, err error) {
	proj, err := i.projectRepo.FindByID(ctx, p.ID)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionEdit, proj.Workspace()); err != nil {
		return nil, err
	}
	// The plan is asked before the transaction so the call never holds one open,
	// but the decision below uses the project as read inside it: re-sending
	// PRIVATE must not pass because the project was private when first read and
	// has been made public since.
	wantsPrivate := p.Visibility != nil && *p.Visibility == project.VisibilityPrivate
	var privateAllowed bool
	var privateErr error
	if wantsPrivate {
		privateAllowed, privateErr = i.canCreatePrivate(ctx, proj.Workspace())
	}

	var prj *project.Project
	var lockChanged bool
	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		var err error
		prj, err = i.projectRepo.FindByID(ctx, p.ID)
		if err != nil {
			return err
		}

		// Only a change is refused, so a project made private on a paid plan
		// stays private after a downgrade; it just cannot be made private again.
		if wantsPrivate && prj.Visibility() != project.VisibilityPrivate {
			if privateErr != nil {
				return privateErr
			}
			if !privateAllowed {
				return interfaces.ErrPrivateProjectNotAllowed
			}
		}

		editedAt := prj.UpdatedAt()
		if p.Name != nil {
			prj.SetUpdateName(*p.Name)
		}
		if p.Description != nil {
			prj.SetUpdateDescription(*p.Description)
		}
		if p.Archived != nil {
			prj.SetArchived(*p.Archived)
		}
		if p.IsBasicAuthActive != nil {
			prj.SetIsBasicAuthActive(*p.IsBasicAuthActive)
		}
		if p.IsLocked != nil {
			lockChanged = prj.IsLocked() != *p.IsLocked
			prj.SetIsLocked(*p.IsLocked)
		}
		if p.BasicAuthUsername != nil {
			prj.SetBasicAuthUsername(*p.BasicAuthUsername)
		}
		if p.BasicAuthPassword != nil {
			prj.SetBasicAuthPassword(*p.BasicAuthPassword)
		}
		if err := applyProjectMetadata(prj, projectMetadataParam{
			Alias:      p.Alias,
			Visibility: p.Visibility,
			Readme:     p.Readme,
			License:    p.License,
			Topics:     p.Topics,
		}); err != nil {
			return err
		}
		if p.Alias != nil {
			if err := i.ensureAliasAvailable(ctx, prj); err != nil {
				return err
			}
		}
		// Every setter bumps updatedAt, so an unchanged time means the input set
		// nothing and the last editor stays as it was.
		if !prj.UpdatedAt().Equal(editedAt) {
			stampUpdatedBy(ctx, prj)
		}

		return i.projectRepo.Save(ctx, prj)
	}); err != nil {
		return nil, err
	}
	if lockChanged {
		i.signalProjectLock(ctx, prj)
	}
	return prj, nil
}

// lockSignalAttempts bounds how often signalProjectLock tries to reach the
// websocket server, and lockSignalAttemptTimeout how long each try may take,
// so a websocket server that hangs delays the mutation by seconds at most.
const (
	lockSignalAttempts       = 3
	lockSignalAttemptTimeout = 2 * time.Second
)

// signalProjectLock tells the websocket server about a committed lock change,
// so peers already editing the project lose (or regain) write access. New
// connections are checked against the saved project anyway, so a failure is
// logged rather than returned: the lock itself is saved.
func (i *Project) signalProjectLock(ctx context.Context, prj *project.Project) {
	if i.websocket == nil {
		return
	}
	// The change is committed, so a client hanging up does not stop the signal.
	ctx = context.WithoutCancel(ctx)
	fail := func(err error) {
		log.Errorfc(ctx, "project: lock change of %s (locked=%t) did not reach the websocket server, so editors already connected keep their access: %v",
			prj.ID(), prj.IsLocked(), err)
	}
	for attempt := 1; ; attempt++ {
		attemptCtx, cancel := context.WithTimeout(ctx, lockSignalAttemptTimeout)
		err := i.websocket.SetProjectLock(attemptCtx, prj.ID().String(), prj.IsLocked(), prj.UpdatedAt())
		cancel()
		if err == nil {
			return
		}
		// A refusal is a configuration problem, such as a wrong API secret.
		if errors.Is(err, interfaces.ErrWebsocketRequestRejected) || attempt == lockSignalAttempts {
			fail(err)
			return
		}
		time.Sleep(i.lockSignalBackoff * time.Duration(attempt))
	}
}

// callerID is the signed-in user's ID, or nil when the call has no user.
func callerID(ctx context.Context) *accountsid.UserID {
	u := adapter.User(ctx)
	if u == nil {
		return nil
	}
	uid := u.ID()
	return &uid
}

// stampUpdatedBy records the caller as p's last editor. A call with no user
// leaves the previous editor in place rather than clearing it.
func stampUpdatedBy(ctx context.Context, p *project.Project) {
	if uid := callerID(ctx); uid != nil {
		p.SetUpdatedBy(uid)
	}
}

func (i *Project) CanCreatePrivate(ctx context.Context, wid accountsid.WorkspaceID) (bool, error) {
	if err := i.checkPermission(ctx, rbac.ActionRead, wid); err != nil {
		return false, err
	}
	return i.canCreatePrivate(ctx, wid)
}

// CanScheduleHourly gives the same answer Trigger.Create and Trigger.Update act
// on, so the UI offers an hourly schedule exactly when saving one would pass.
func (i *Project) CanScheduleHourly(ctx context.Context, wid accountsid.WorkspaceID) (bool, error) {
	if err := i.checkPermission(ctx, rbac.ActionRead, wid); err != nil {
		return false, err
	}
	return i.planLimits.hourlyAllowed(ctx, wid) == nil, nil
}

// canCreatePrivate asks the plan policy. Without a policy checker every
// workspace may have private projects.
func (i *Project) canCreatePrivate(ctx context.Context, wid accountsid.WorkspaceID) (bool, error) {
	if i.policyChecker == nil {
		return true, nil
	}
	res, err := i.policyChecker.CheckPolicy(ctx, gateway.PolicyCheckRequest{
		CheckType:   gateway.PolicyCheckPrivateProjectCreation,
		WorkspaceID: wid,
		Value:       1,
	})
	if err != nil {
		return false, err
	}
	return res.Allowed, nil
}

// ensureVisibilityAllowed rejects making a project private when the plan does
// not allow it. Public is always allowed. It runs before any transaction so the
// policy call never holds one open.
func (i *Project) ensureVisibilityAllowed(ctx context.Context, wid accountsid.WorkspaceID, v *project.Visibility) error {
	if v == nil || *v != project.VisibilityPrivate {
		return nil
	}
	allowed, err := i.canCreatePrivate(ctx, wid)
	if err != nil {
		return err
	}
	if !allowed {
		return interfaces.ErrPrivateProjectNotAllowed
	}
	return nil
}

func (i *Project) CheckAlias(ctx context.Context, wid accountsid.WorkspaceID, alias string, pid *id.ProjectID) (bool, error) {
	if err := i.checkPermission(ctx, rbac.ActionRead, wid); err != nil {
		return false, err
	}

	var own id.ProjectID
	if pid != nil {
		own = *pid
	}
	if err := project.ValidateAlias(alias, own); err != nil {
		return false, err
	}

	other, err := i.projectRepo.FindByAlias(ctx, wid, alias)
	if errors.Is(err, rerror.ErrNotFound) {
		return true, nil
	}
	if err != nil {
		return false, err
	}
	return pid != nil && other.ID() == *pid, nil
}

func (i *Project) SetStar(ctx context.Context, pid id.ProjectID, starred bool) (*project.Project, error) {
	u := adapter.User(ctx)
	if u == nil {
		return nil, interfaces.ErrOperationDenied
	}

	proj, err := i.projectRepo.FindByID(ctx, pid)
	if err != nil {
		return nil, err
	}
	if !isOpen(proj) {
		if err := i.checkPermission(ctx, rbac.ActionRead, proj.Workspace()); err != nil {
			return nil, err
		}
	}

	if err := i.projectRepo.SetStar(ctx, pid, accountsid.UserID(u.ID()), starred); err != nil {
		return nil, err
	}
	return i.projectRepo.FindByID(ctx, pid)
}

// ensureAliasAvailable gives a clear error before the write. A race between two
// writers is decided by the unique (workspace, alias) index in either database.
func (i *Project) ensureAliasAvailable(ctx context.Context, p *project.Project) error {
	other, err := i.projectRepo.FindByAlias(ctx, p.Workspace(), p.Alias())
	if errors.Is(err, rerror.ErrNotFound) {
		return nil
	}
	if err != nil {
		return err
	}
	if other.ID() != p.ID() {
		return interfaces.ErrProjectAliasAlreadyUsed
	}
	return nil
}

type projectMetadataParam struct {
	Alias      *string
	Visibility *project.Visibility
	Readme     *string
	License    *string
	Topics     []string
}

func applyProjectMetadata(p *project.Project, m projectMetadataParam) error {
	if m.Alias != nil {
		if err := p.SetAlias(*m.Alias); err != nil {
			return err
		}
	}
	if m.Visibility != nil {
		if err := p.SetVisibility(*m.Visibility); err != nil {
			return err
		}
	}
	if m.Readme != nil {
		p.SetReadme(*m.Readme)
	}
	if m.License != nil {
		p.SetLicense(*m.License)
	}
	if m.Topics != nil {
		if err := p.SetTopics(m.Topics); err != nil {
			return err
		}
	}
	return nil
}

func (i *Project) Delete(ctx context.Context, projectID id.ProjectID) (err error) {
	proj, err := i.projectRepo.FindByID(ctx, projectID)
	if err != nil {
		return err
	}
	if proj == nil {
		return rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionDelete, proj.Workspace()); err != nil {
		return err
	}

	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		prj, err := i.projectRepo.FindByID(ctx, projectID)
		if err != nil {
			return err
		}

		deleter := ProjectDeleter{
			File:    i.file,
			Project: i.projectRepo,
		}
		if err := deleter.Delete(ctx, prj, true); err != nil {
			return err
		}

		return i.jobRepo.RemoveByProject(ctx, projectID)
	}); err != nil {
		return err
	}

	// Only now is the project row durably gone: deleting the document earlier
	// would destroy it even if the transaction failed or was retried.
	if i.websocket != nil {
		if err := i.websocket.DeleteDocument(ctx, projectID.String()); err != nil {
			log.Errorfc(ctx, "project: could not delete websocket document for %s: %v", projectID, err)
		}
	}

	return nil
}

func (i *Project) Run(ctx context.Context, p interfaces.RunProjectParam) (_ *job.Job, err error) {
	ctx, span := otel.Tracer(tracerName).Start(ctx, "interactor.Project.Run")
	span.SetAttributes(attribute.String("project.id", p.ProjectID.String()))
	defer func() {
		if err != nil {
			span.RecordError(err)
		}
		span.End()
	}()

	proj, err := i.projectRepo.FindByID(ctx, p.ProjectID)
	if err != nil {
		return nil, err
	}
	if proj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionAny, proj.Workspace()); err != nil {
		return nil, err
	}

	if p.Workflow == nil {
		return nil, nil
	}

	admission, err := i.planLimits.ensureCanRunDebug(ctx, proj.Workspace())
	if err != nil {
		return nil, err
	}
	// A run that fails before it is dispatched did not run, so it does not
	// count toward the hour's debug runs.
	defer func() { admission.settle(ctx, err) }()

	if err := i.websocket.FlushToGCS(ctx, p.ProjectID.String()); err != nil {
		return nil, err
	}
	// The run's version records the workflow as it was run.
	saveActionVersion(ctx, i.websocket, p.ProjectID.String(), ws.VersionLabelRun)

	useCloudRun := i.cloudRunWorker != nil

	doc, err := i.websocket.GetLatest(ctx, p.ProjectID.String())
	if err != nil {
		return nil, fmt.Errorf("failed to get latest project snapshot: %v", err)
	}
	projectID := p.ProjectID
	projectVersion := doc.Version

	debug := true

	j, err := job.New().
		NewID().
		Debug(&debug).
		ProjectID(&projectID).
		ProjectVersion(&projectVersion).
		Workspace(proj.Workspace()).
		RunBy(callerID(ctx)).
		Status(job.StatusPending).
		StartedAt(time.Now()).
		Build()
	if err != nil {
		return nil, err
	}

	workflowURL, err := i.file.UploadWorkflow(ctx, p.Workflow)
	if err != nil {
		return nil, err
	}
	workflowURLStr := workflowURL.String()
	j.SetWorkflowURL(workflowURLStr)

	metadataURL, err := i.file.UploadMetadata(ctx, j.ID().String(), []string{})
	if err != nil {
		return nil, fmt.Errorf("failed to upload metadata: %v", err)
	}
	if metadataURL != nil {
		j.SetMetadataURL(metadataURL.String())
	}

	j.SetParameters(withProject(p.Parameters, &projectID))

	// Not in a transaction: the save reserves the plan's slot itself, and a
	// transaction would make it refuse runs that start together.
	if err := admission.save(ctx, j); err != nil {
		return nil, err
	}

	if !useCloudRun {
		// Submitted after the save, so a failure here leaves a job the user can
		// see rather than an untracked cloud job.
		gcpJobID, err := i.batch.SubmitJob(ctx, j.ID(), workflowURLStr, j.MetadataURL(), nil, p.ProjectID, proj.Workspace(), p.PreviousJobID, p.StartNodeID, admission.maxRun)
		// A job Batch may have made anyway can still run, so its use is kept
		// unless the job is known not to exist.
		admission.markSubmitted(err)
		if err != nil {
			failJob(ctx, i.jobRepo, j, err)
			return nil, fmt.Errorf("failed to submit job: %v", err)
		}
		j.SetGCPJobID(gcpJobID)

		if err := i.jobRepo.Save(ctx, j); err != nil {
			return nil, err
		}
	}
	logJobEvent(ctx, jobEventSubmitted, j, "trigger", jobTriggerManual)

	if useCloudRun {
		if i.job != nil {
			// Run on Cloud Run; the standard monitoring loop finalizes the job.
			i.job.RunCloudRunWorker(j, gateway.RunJobParam{
				JobID:          j.ID(),
				WorkflowURL:    workflowURLStr,
				MetadataURL:    j.MetadataURL(),
				Variables:      nil,
				PreviousJobID:  p.PreviousJobID,
				StartNodeID:    p.StartNodeID,
				MaxRunDuration: admission.maxRun,
			}, func() {
				// The worker refused the run before starting it, so it did not
				// run. A failure that may follow a start keeps its count.
				admission.refund(ctx)
			})
			// Handed to the worker, which gives the use back itself if it
			// refuses the run.
			admission.markSubmitted(nil)
			if err := i.job.StartMonitoring(ctx, j); err != nil {
				return j, fmt.Errorf("failed to start job monitoring: %v", err)
			}
		}
	} else {
		if i.job != nil {
			if err := i.job.StartMonitoring(ctx, j); err != nil {
				return j, fmt.Errorf("failed to start job monitoring: %v", err)
			}
		}
	}

	return j, nil
}

// previewSampleSizeCap bounds the per-source sample count to keep probe cost
// finite. A nil sampleSize is passed through so the engine applies its own
// default.
const previewSampleSizeCap = 1000

// PreviewSchema runs the engine's dynamic probe-schema over the live editor
// graph. It mirrors Run's orchestration (flush Yjs -> GCS, snapshot, persisted
// Job, Cloud Run worker dispatch with Batch fallback, monitoring) but is a fully
// dedicated code path: it never calls Run, tags the job Mode=preview-schema, does
// NOT upload metadata (the probe does not consume it), and dispatches through the
// worker's dedicated probe-schema route.
func (i *Project) PreviewSchema(ctx context.Context, p interfaces.PreviewSchemaParam) (_ *job.Job, err error) {
	ctx, span := otel.Tracer(tracerName).Start(ctx, "interactor.Project.PreviewSchema")
	span.SetAttributes(attribute.String("project.id", p.ProjectID.String()))
	defer func() {
		if err != nil {
			span.RecordError(err)
		}
		span.End()
	}()

	prj, err := i.projectRepo.FindByID(ctx, p.ProjectID)
	if err != nil {
		return nil, err
	}
	if prj == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionRead, prj.Workspace()); err != nil {
		return nil, err
	}

	if p.Workflow == nil {
		return nil, interfaces.ErrWorkflowFileRequired
	}

	if err := i.websocket.FlushToGCS(ctx, p.ProjectID.String()); err != nil {
		return nil, err
	}

	variables := parametersToVariables(p.Parameters)
	sampleSize := capSampleSize(p.SampleSize)
	useCloudRun := i.cloudRunWorker != nil

	doc, err := i.websocket.GetLatest(ctx, p.ProjectID.String())
	if err != nil {
		return nil, fmt.Errorf("failed to get latest project snapshot: %v", err)
	}
	projectID := p.ProjectID
	projectVersion := doc.Version

	debug := true

	// Built before the transaction: the closure is retried on a serialization
	// failure, and a job ID minted inside it would submit a second probe job and
	// leave an orphaned workflow object on every attempt.
	j, err := job.New().
		NewID().
		Debug(&debug).
		Mode(job.ModePreviewSchema).
		ProjectID(&projectID).
		ProjectVersion(&projectVersion).
		Workspace(prj.Workspace()).
		RunBy(callerID(ctx)).
		Status(job.StatusPending).
		StartedAt(time.Now()).
		Build()
	if err != nil {
		return nil, err
	}

	workflowURL, err := i.file.UploadWorkflow(ctx, p.Workflow)
	if err != nil {
		return nil, err
	}
	workflowURLStr := workflowURL.String()
	j.SetWorkflowURL(workflowURLStr)

	// Intentionally NO UploadMetadata: probe-schema does not consume metadata.

	j.SetParameters(withProject(p.Parameters, &projectID))
	// The report URL is surfaced via outputURLs on completion by
	// Job.updateJobArtifacts, not here: the artifact does not exist until the
	// worker writes it (and never on failure), so setting it at creation time
	// would hand clients a URL that 404s.

	if err := i.transaction.WithinTransaction(ctx, func(ctx context.Context) error {
		return i.jobRepo.Save(ctx, j)
	}); err != nil {
		return nil, err
	}

	reportURL := i.file.GetJobPreviewSchemaUploadURI(j.ID().String())

	if !useCloudRun {
		// Submitted after commit so a retry cannot double-dispatch, and a failure
		// here leaves a job the user can see rather than an untracked probe job.
		gcpJobID, err := i.batch.SubmitProbeJob(ctx, j.ID(), workflowURLStr, variables, sampleSize, reportURL, p.ProjectID, prj.Workspace())
		if err != nil {
			failJob(ctx, i.jobRepo, j, err)
			return nil, fmt.Errorf("failed to submit probe job: %v", err)
		}
		j.SetGCPJobID(gcpJobID)

		if err := i.jobRepo.Save(ctx, j); err != nil {
			return nil, err
		}
	}
	logJobEvent(ctx, jobEventSubmitted, j, "trigger", jobTriggerManual)

	if useCloudRun {
		if i.job != nil {
			// Dispatch on Cloud Run via the dedicated probe-schema route; the
			// standard monitoring loop finalizes the job.
			i.job.PreviewSchemaCloudRunWorker(j, gateway.ProbeSchemaParam{
				JobID:       j.ID(),
				WorkflowURL: workflowURLStr,
				ReportURL:   reportURL,
				Variables:   variables,
				SampleSize:  sampleSize,
			})
			if err := i.job.StartMonitoring(ctx, j); err != nil {
				return j, fmt.Errorf("failed to start job monitoring: %v", err)
			}
		}
	} else {
		if i.job != nil {
			if err := i.job.StartMonitoring(ctx, j); err != nil {
				return j, fmt.Errorf("failed to start job monitoring: %v", err)
			}
		}
	}

	return j, nil
}

// capSampleSize bounds an optional sample size to keep probe cost finite. A nil
// input is passed through so the engine applies its own default.
func capSampleSize(s *int) *int {
	if s == nil {
		return nil
	}
	v := *s
	if v < 1 {
		v = 1
	}
	if v > previewSampleSizeCap {
		v = previewSampleSizeCap
	}
	return &v
}

// parametersToVariables renders project parameters as engine --var key/values.
func parametersToVariables(params []*parameter.Parameter) map[string]string {
	if len(params) == 0 {
		return nil
	}
	vars := make(map[string]string, len(params))
	for _, p := range params {
		if p == nil {
			continue
		}
		// A parameter with no default must not be sent: stringifying nil yields
		// the literal "<nil>", which would override the workflow's variables.get(...)
		// resolution / the engine default. Leave it unset instead.
		dv := p.DefaultValue()
		if dv == nil {
			continue
		}
		vars[p.Name()] = fmt.Sprintf("%v", dv)
	}
	return vars
}
