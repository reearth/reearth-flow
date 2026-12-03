package interactor

import (
	"context"
	"errors"
	"fmt"
	"runtime/debug"
	"sync"
	"sync/atomic"
	"time"

	"github.com/google/uuid"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/featureview"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
)

// renderTimeout bounds the worker call. The worker stops a render at 100
// seconds and writes a failed report, so this runs out only when the worker
// never answers.
const renderTimeout = 2 * time.Minute

// renderClaimLifetime is how long a render's claim on its view lasts. It is
// above renderWorkTimeout, so a claim never expires while its render runs.
const renderClaimLifetime = renderWorkTimeout + 15*time.Second

// renderJoinPoll is how often a request waiting for a render on another API
// instance checks whether that render has ended.
const renderJoinPoll = time.Second

// IntermediateDataView renders the intermediate data a finished run left on one
// output port into a form a viewer can open. A render runs apart from the
// request that started it, and a request for a view that is already rendering
// waits for that render instead of starting another.
type IntermediateDataView struct {
	jobRepo           repo.Job
	file              gateway.File
	cloudRunWorker    gateway.CloudRunWorker
	permissionChecker gateway.PermissionChecker
	planLimits        planLimits
	claims            repo.ViewRenderClaim
	renders           viewRenders
	// pollInterval overrides renderJoinPoll when set.
	pollInterval time.Duration
}

func NewIntermediateDataView(
	r *repo.Container,
	gr *gateway.Container,
	permissionChecker gateway.PermissionChecker,
) interfaces.IntermediateDataView {
	return &IntermediateDataView{
		jobRepo:           r.Job,
		file:              gr.File,
		cloudRunWorker:    gr.CloudRunWorker,
		permissionChecker: permissionChecker,
		planLimits:        newPlanLimits(r, gr, nil),
		claims:            r.ViewRenderClaim,
	}
}

// checkPermission guards views with the edge resource. Viewing a run's
// intermediate data is a read, so every role that can see the run's jobs can
// render its views. The table itself is fetched through the /artifacts route,
// not behind this check.
func (i *IntermediateDataView) checkPermission(ctx context.Context, action string, workspaceID ...accountsid.WorkspaceID) error {
	return checkPermission(ctx, i.permissionChecker, rbac.ResourceEdge, action, workspaceID...)
}

func (i *IntermediateDataView) Render(
	ctx context.Context,
	p interfaces.RenderIntermediateDataViewParam,
) (*interfaces.IntermediateDataViewResult, error) {
	source, err := i.authorizedSourceJob(ctx, p.JobID)
	if err != nil {
		return nil, err
	}

	if err := featureview.ValidateFileID(p.FileID); err != nil {
		return nil, err
	}
	if err := p.Request.Validate(); err != nil {
		return nil, err
	}
	p.Request.ServedFrom = i.file.GetFeatureViewURL(p.JobID.String(), p.FileID, "")
	p.Request.EngineVersion = i.engineVersion(ctx)
	view := repo.ViewKey{JobID: p.JobID, FileID: p.FileID, Key: p.Request.Key()}

	return i.renderOrJoin(ctx, source, p, view, true)
}

// renderOrJoin answers from a reusable report, joins a render of the view that
// is already running, or starts one. retry lets a joined render that ended
// without a report be followed by one more attempt.
func (i *IntermediateDataView) renderOrJoin(
	ctx context.Context,
	source *job.Job,
	p interfaces.RenderIntermediateDataViewParam,
	view repo.ViewKey,
	retry bool,
) (*interfaces.IntermediateDataViewResult, error) {
	// A rendered view is a pure function of the request, and the key encodes
	// every input, so a view that is still there is reused. A cached failure is
	// not, so asking again retries it.
	existing, err := i.readReport(ctx, p.JobID, p.FileID, view.Key)
	if err != nil {
		return nil, err
	}
	if existing != nil && existing.Status != featureview.StatusFailed {
		reusable, err := i.viewStillPresent(ctx, p.JobID, p.FileID, view.Key, existing)
		if err != nil {
			return nil, err
		}
		if reusable {
			return i.result(ctx, p.JobID, p.FileID, view.Key, p.Request.Shape, existing), nil
		}
	}

	if i.cloudRunWorker == nil {
		return nil, interfaces.ErrViewsUnavailable
	}

	inputURI, found, err := i.file.ResolveIntermediateDataURI(ctx, p.JobID.String(), p.FileID)
	if err != nil {
		return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to resolve intermediate data", err)
	}
	if !found {
		return nil, fmt.Errorf("%w: %s on job %s", interfaces.ErrIntermediateDataNotFound, p.FileID, p.JobID)
	}

	// Joining comes before taking a slot, so waiting for someone else's render
	// never counts against the cap.
	if res, answered, err := i.joinRunning(ctx, source, p, view, retry); answered {
		return res, err
	}

	// The slot is taken before the claim, so a request the cap refuses never
	// holds a claim that others would wait on.
	done, err := i.planLimits.startRender(ctx, source.Workspace(), adapter.User(ctx))
	if err != nil {
		// A render of this view that started after the look above may hold the
		// slot this request was refused, so it is joined rather than refused.
		if errors.Is(err, interfaces.ErrConcurrentRenderLimit) {
			if res, answered, err := i.joinRunning(ctx, source, p, view, retry); answered {
				return res, err
			}
		}
		return nil, err
	}
	holder := uuid.NewString()
	won, err := i.claims.Claim(ctx, view, holder, renderClaimLifetime)
	if err != nil {
		done()
		return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to claim the render", err)
	}
	if !won {
		done()
		return i.join(ctx, source, p, view, retry)
	}

	r := i.renders.start(view)
	go i.renderInBackground(ctx, p, view, holder, inputURI, r, done)
	return r.wait(ctx)
}

// joinRunning waits for a render of the view that is running on any instance.
// It reports whether it answered the request, which it does when it finds such
// a render or cannot look for one.
func (i *IntermediateDataView) joinRunning(
	ctx context.Context,
	source *job.Job,
	p interfaces.RenderIntermediateDataViewParam,
	view repo.ViewKey,
	retry bool,
) (*interfaces.IntermediateDataViewResult, bool, error) {
	if r := i.renders.get(view); r != nil {
		res, err := r.wait(ctx)
		return res, true, err
	}
	live, err := i.claims.FindLive(ctx, view)
	if err != nil {
		return nil, true, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to look for a render in progress", err)
	}
	if live == nil {
		return nil, false, nil
	}
	res, err := i.join(ctx, source, p, view, retry)
	return res, true, err
}

// join waits for a render of the view that another API instance is running,
// then answers from the report it left.
func (i *IntermediateDataView) join(
	ctx context.Context,
	source *job.Job,
	p interfaces.RenderIntermediateDataViewParam,
	view repo.ViewKey,
	retry bool,
) (*interfaces.IntermediateDataViewResult, error) {
	poll := i.pollInterval
	if poll <= 0 {
		poll = renderJoinPoll
	}
	ticker := time.NewTicker(poll)
	defer ticker.Stop()
	for {
		// The claim may have gone to a render on this instance since the last look.
		if r := i.renders.get(view); r != nil {
			return r.wait(ctx)
		}
		live, err := i.claims.FindLive(ctx, view)
		if err != nil {
			return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to check a render in progress", err)
		}
		if live == nil {
			break
		}
		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-ticker.C:
		}
	}

	report, err := i.readReport(ctx, p.JobID, p.FileID, view.Key)
	if err != nil {
		return nil, err
	}
	// A failed report is the joined render's outcome, so unlike in renderOrJoin
	// it is answered, not retried.
	if report != nil {
		present, err := i.viewStillPresent(ctx, p.JobID, p.FileID, view.Key, report)
		if err != nil {
			return nil, err
		}
		if present {
			return i.result(ctx, p.JobID, p.FileID, view.Key, p.Request.Shape, report), nil
		}
	}

	// The render ended without a usable report: the workers turned it away or
	// its instance stopped.
	if !retry {
		return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to render the view",
			fmt.Errorf("the render of %s/%s/%s that this request joined ended without a report", p.JobID, p.FileID, view.Key))
	}
	return i.renderOrJoin(ctx, source, p, view, false)
}

// renderInBackground runs a claimed render to its end whether or not the
// request that started it is still waiting. It gives back the claim and the
// render slot before r reports the outcome.
func (i *IntermediateDataView) renderInBackground(
	reqCtx context.Context,
	p interfaces.RenderIntermediateDataViewParam,
	view repo.ViewKey,
	holder, inputURI string,
	r *viewRender,
	done func(),
) {
	ctx, cancel := context.WithTimeout(context.WithoutCancel(reqCtx), renderWorkTimeout)
	defer cancel()
	defer func() {
		if rec := recover(); rec != nil {
			log.Errorfc(ctx, "intermediateDataView: render of %s/%s/%s panicked: %v\n%s", p.JobID, p.FileID, view.Key, rec, debug.Stack())
			r.result = nil
			r.err = rerror.ErrInternalByWithContextAndLabel(ctx, "failed to render the view", fmt.Errorf("panic: %v", rec))
		}
		i.renders.remove(view, r)
		releaseCtx, cancelRelease := context.WithTimeout(context.WithoutCancel(reqCtx), 10*time.Second)
		defer cancelRelease()
		if err := i.claims.Release(releaseCtx, view, holder); err != nil {
			log.Warnfc(ctx, "intermediateDataView: could not release the claim on %s/%s/%s, it expires on its own: %v", p.JobID, p.FileID, view.Key, err)
		}
		done()
		if n := r.waiters.Load(); n > 1 {
			log.Infofc(ctx, "intermediateDataView: render of %s/%s/%s was waited for by %d requests", p.JobID, p.FileID, view.Key, n)
		}
		close(r.done)
	}()

	r.result, r.err = i.renderClaimed(ctx, p, view.Key, inputURI)
}

// renderClaimed renders a view this instance holds the claim on.
func (i *IntermediateDataView) renderClaimed(
	ctx context.Context,
	p interfaces.RenderIntermediateDataViewParam,
	key, inputURI string,
) (*interfaces.IntermediateDataViewResult, error) {
	// Another render may have finished between the request's look at the report
	// and winning the claim.
	existing, err := i.readReport(ctx, p.JobID, p.FileID, key)
	if err != nil {
		return nil, err
	}
	if existing != nil && existing.Status != featureview.StatusFailed {
		reusable, err := i.viewStillPresent(ctx, p.JobID, p.FileID, key, existing)
		if err != nil {
			return nil, err
		}
		if reusable {
			return i.result(ctx, p.JobID, p.FileID, key, p.Request.Shape, existing), nil
		}
	}

	// The outcome is read back from the report, so an earlier report has to go
	// first or a render that dies without writing one is answered with it.
	if existing != nil {
		if err := i.file.DeleteFeatureViewReport(ctx, p.JobID.String(), p.FileID, key); err != nil {
			return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to clear the previous view report", err)
		}
	}

	return i.render(ctx, p, key, inputURI)
}

// viewRenders are the renders this API instance is running, by view, so a
// request on the same instance can wait for one without polling.
type viewRenders struct {
	m  map[repo.ViewKey]*viewRender
	mu sync.Mutex
}

// viewRender is one render in progress. Its result and err are set before done
// is closed.
type viewRender struct {
	done   chan struct{}
	result *interfaces.IntermediateDataViewResult
	err    error
	// waiters counts the requests that have waited for the render.
	waiters atomic.Int32
}

func (v *viewRenders) get(view repo.ViewKey) *viewRender {
	v.mu.Lock()
	defer v.mu.Unlock()
	return v.m[view]
}

func (v *viewRenders) start(view repo.ViewKey) *viewRender {
	v.mu.Lock()
	defer v.mu.Unlock()
	if v.m == nil {
		v.m = map[repo.ViewKey]*viewRender{}
	}
	r := &viewRender{done: make(chan struct{})}
	v.m[view] = r
	return r
}

func (v *viewRenders) remove(view repo.ViewKey, r *viewRender) {
	v.mu.Lock()
	defer v.mu.Unlock()
	if v.m[view] == r {
		delete(v.m, view)
	}
}

// wait returns the render's outcome, or the context's error if the request
// ends first; the render carries on either way.
func (r *viewRender) wait(ctx context.Context) (*interfaces.IntermediateDataViewResult, error) {
	r.waiters.Add(1)
	select {
	case <-r.done:
		return r.result, r.err
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

func (i *IntermediateDataView) render(
	ctx context.Context,
	p interfaces.RenderIntermediateDataViewParam,
	key, inputURI string,
) (*interfaces.IntermediateDataViewResult, error) {
	renderCtx, cancel := context.WithTimeout(ctx, renderTimeout)
	defer cancel()

	// Sent for every tiles view, since only the engine knows whether it will
	// be vector tiles; a 3D tileset ignores it.
	var tilesURL *string
	if p.Request.Shape == featureview.ShapeTiles && p.Request.ServedFrom != "" {
		u := featureview.VectorTilesURL(i.file.GetFeatureViewURL(p.JobID.String(), p.FileID, key))
		tilesURL = &u
	}

	status, renderErr := i.cloudRunWorker.RenderView(renderCtx, gateway.RenderViewParam{
		InputURI:  inputURI,
		OutputURI: i.file.GetFeatureViewUploadURI(p.JobID.String(), p.FileID),
		ReportURI: i.file.GetFeatureViewReportUploadURI(p.JobID.String(), p.FileID, key),
		Name:      key,
		Shape:     p.Request.Shape,
		Row:       p.Request.Selection.Row,
		Filter:    p.Request.Selection.Filter,
		TilesURL:  tilesURL,
		Options:   p.Request.Options,
	})

	// Read the report before judging the call. A render that drew nothing exits
	// successfully and says why in the report, so the report is more
	// informative than the status whenever it exists. Any report found here is
	// this render's: renderClaimed cleared the previous one before dispatching.
	report, err := i.readReport(ctx, p.JobID, p.FileID, key)
	if err != nil {
		return nil, err
	}
	if report != nil {
		// A worker redeployed inside the version cache's window renders as the
		// new engine under a key built for the old one. The view is still
		// sound, and the key catches up when the cache does.
		if report.EngineVersion != "" && report.EngineVersion != p.Request.EngineVersion {
			log.Warnfc(ctx, "intermediateDataView: %s/%s/%s was keyed for engine %q but rendered by %q",
				p.JobID, p.FileID, key, p.Request.EngineVersion, report.EngineVersion)
		}
		// The report is what the caller sees, but a call that also failed is
		// still worth a trace in the log.
		if renderErr != nil {
			log.Warnfc(ctx, "intermediateDataView: render of %s/%s/%s reported %s and failed: %v",
				p.JobID, p.FileID, key, report.Status, renderErr)
		}
		return i.result(ctx, p.JobID, p.FileID, key, p.Request.Shape, report), nil
	}

	// No report and no view: the render did not get far enough to record an
	// outcome, so there is nothing to show the user but the failure itself.
	//
	// A full worker pool turned the render away before it ran, and running out
	// of our own wait means the worker never answered: a render that is merely
	// slow is stopped by the worker and answered from its failed report above.
	// Both are said plainly. Any other failure is the infrastructure's, and its
	// detail — worker stderr, storage paths — is logged, not returned.
	if errors.Is(renderErr, gateway.ErrWorkerBusy) {
		log.Warnfc(ctx, "intermediateDataView: render of %s/%s/%s turned away: %v", p.JobID, p.FileID, key, renderErr)
		return nil, interfaces.ErrViewWorkersBusy
	}
	if errors.Is(renderErr, context.DeadlineExceeded) {
		log.Warnfc(ctx, "intermediateDataView: render of %s/%s/%s timed out: %v", p.JobID, p.FileID, key, renderErr)
		return nil, interfaces.ErrRenderTimedOut
	}
	if renderErr != nil {
		return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to render the view", renderErr)
	}
	return nil, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to render the view",
		fmt.Errorf("the renderer reported %s but wrote no report for %s", status, key))
}

// engineVersion is the engine the worker runs, for the view key, or "" when it
// cannot be learned. An unknown version keys a view as it was keyed before
// versions were part of the key, so a worker that cannot answer yet, such as
// one deployed before it could, costs nothing but the version's protection.
func (i *IntermediateDataView) engineVersion(ctx context.Context) string {
	if i.cloudRunWorker == nil {
		return ""
	}
	v, err := i.cloudRunWorker.EngineVersion(ctx)
	if err != nil {
		log.Warnfc(ctx, "intermediateDataView: keying views without an engine version: %v", err)
		return ""
	}
	return v
}

func (i *IntermediateDataView) Get(
	ctx context.Context,
	jobID id.JobID,
	fileID, key string,
) (*interfaces.IntermediateDataViewResult, error) {
	if _, err := i.authorizedSourceJob(ctx, jobID); err != nil {
		return nil, err
	}
	if err := featureview.ValidateFileID(fileID); err != nil {
		return nil, err
	}
	// The key is client-supplied here and becomes a storage path segment, so it
	// is checked before any read rather than only for emptiness. A malformed
	// key is an error rather than "no view", the same as a malformed job id.
	if err := featureview.ValidateViewKey(key); err != nil {
		return nil, err
	}

	report, err := i.readReport(ctx, jobID, fileID, key)
	if err != nil {
		return nil, err
	}
	if report == nil {
		// No report means no render has finished: an expected state, not a
		// failure, so it is answered with no view rather than an error.
		return nil, nil
	}

	// A report outlives the view it describes, so a ready one whose entry point
	// has been swept would otherwise be answered READY with a URL that 404s.
	// Get does not render, so the honest answer is that there is no view.
	present, err := i.viewStillPresent(ctx, jobID, fileID, key, report)
	if err != nil {
		return nil, err
	}
	if !present {
		return nil, nil
	}

	// Get has no request to fall back on, so a report that recorded no shape —
	// an unreadable one — is described by the key, which names the shape the
	// view was rendered for.
	keyShape, _ := featureview.ShapeFromKey(key)
	return i.result(ctx, jobID, fileID, key, keyShape, report), nil
}

func (i *IntermediateDataView) authorizedSourceJob(ctx context.Context, jobID id.JobID) (*job.Job, error) {
	source, err := i.jobRepo.FindByID(ctx, jobID)
	if err != nil {
		return nil, err
	}
	if source == nil {
		return nil, rerror.ErrNotFound
	}
	if err := i.checkPermission(ctx, rbac.ActionRead, source.Workspace()); err != nil {
		return nil, err
	}

	// The feature writer appends as the run proceeds, so a file belonging to an
	// unfinished job may be truncated mid-feature. Rendering it would produce a
	// view that disagrees with the table for no visible reason.
	switch source.Status() {
	case job.StatusCompleted, job.StatusFailed, job.StatusCancelled:
	default:
		return nil, fmt.Errorf("%w: %s is %s", interfaces.ErrJobNotFinished, jobID, source.Status())
	}

	return source, nil
}

// readReport returns a view's recorded outcome, or nil when none exists.
//
// A report that cannot be parsed is reported as a failed view rather than an
// error: the render did happen, the server simply cannot read what it wrote,
// and answering "not rendered" would send the caller into a render loop.
func (i *IntermediateDataView) readReport(
	ctx context.Context,
	jobID id.JobID,
	fileID, key string,
) (*featureview.Report, error) {
	body, err := i.file.ReadFeatureViewReport(ctx, jobID.String(), fileID, key)
	if errors.Is(err, rerror.ErrNotFound) {
		return nil, nil
	}
	// A storage backend with no feature-view support (the local filesystem)
	// cannot hold a view at all, which is the same answer as having no worker.
	if errors.Is(err, gateway.ErrUnsupportedOperation) {
		return nil, interfaces.ErrViewsUnavailable
	}
	if err != nil {
		return nil, fmt.Errorf("failed to read view report: %w", err)
	}
	defer func() {
		if err := body.Close(); err != nil {
			log.Warnfc(ctx, "intermediateDataView: closing report for %s/%s: %v", jobID, key, err)
		}
	}()

	report, err := featureview.ParseReport(body)
	if err != nil {
		log.Errorfc(ctx, "intermediateDataView: unreadable report for %s/%s/%s: %v", jobID, fileID, key, err)
		return featureview.UnreadableReport("the render finished but its report could not be read"), nil
	}

	return report, nil
}

// viewStillPresent reports whether a non-failed cached report can be served as
// it stands.
//
// A report and the view it describes are separate objects with separate
// lifetimes: a retention rule can remove the view and leave the report behind.
// Because a non-failed report is otherwise reused forever, that would pin the
// port to an entry point that 404s with no way to rebuild it. Only a ready
// report has anything to check — empty and unsupported-geometry describe a view
// that was never written — and every one of its layers has to be there.
func (i *IntermediateDataView) viewStillPresent(
	ctx context.Context,
	jobID id.JobID,
	fileID, key string,
	report *featureview.Report,
) (bool, error) {
	if report.Status != featureview.StatusReady {
		return true, nil
	}

	names, err := entryPointNames(key, report)
	if err != nil {
		// A ready report the server cannot resolve to files is not a cache
		// hit; rendering again is the only way it improves.
		log.Warnfc(ctx, "intermediateDataView: unusable cached report for %s/%s/%s: %v", jobID, fileID, key, err)
		return false, nil
	}

	for _, name := range names {
		exists, err := i.file.CheckFeatureViewFileExists(ctx, jobID.String(), fileID, name)
		if err != nil {
			return false, rerror.ErrInternalByWithContextAndLabel(ctx, "failed to check the rendered view", err)
		}
		if !exists {
			log.Infofc(ctx, "intermediateDataView: report for %s/%s/%s outlived its view; re-rendering", jobID, fileID, key)
			return false, nil
		}
	}
	return true, nil
}

// entryPointNames are a ready view's entry points as the server lays them out,
// one per layer, derived from the key and each layer's format rather than read
// out of the report.
//
// The server chose the layout — it passed the key to the renderer as --name —
// so it can name the files itself. The report's own entry points are the
// renderer's word for the same thing, and they would otherwise reach
// GetFeatureViewURL as path segments, where path.Join resolves ".." and a wrong
// or hostile report could address a file outside the view's directory.
func entryPointNames(key string, report *featureview.Report) ([]string, error) {
	layers := report.ViewLayers()
	if len(layers) == 0 {
		return nil, errors.New("a ready report named no format")
	}
	names := make([]string, len(layers))
	for n, layer := range layers {
		name, err := featureview.EntryPointName(key, layer.Format)
		if err != nil {
			return nil, err
		}
		names[n] = name
	}
	return names, nil
}

// result maps a report onto the usecase result, resolving each of the view's
// entry points to a URL a browser can open.
//
// fallbackShape covers a report that recorded no shape; it is what the caller
// asked for, which is the same thing the renderer was given.
func (i *IntermediateDataView) result(
	ctx context.Context,
	jobID id.JobID,
	fileID, key string,
	fallbackShape featureview.Shape,
	report *featureview.Report,
) *interfaces.IntermediateDataViewResult {
	shape := report.Shape
	if shape == "" {
		shape = fallbackShape
	}

	out := &interfaces.IntermediateDataViewResult{
		Key:    key,
		JobID:  jobID,
		FileID: fileID,
		Shape:  shape,
		Status: report.Status,
		Error:  report.Error,
	}

	// The counts explain a view whether or not it drew anything: a partial drop
	// is intended behaviour, so "812 of 900" is not a warning, and "0 of 900"
	// is the whole reason an empty view is empty. A report the server could not
	// read measured nothing, so it answers null rather than a false "0 of 0".
	if report.CountsKnown() {
		selected, rendered := report.SelectedFeatures, report.RenderedFeatures
		out.SelectedFeatures = &selected
		out.RenderedFeatures = &rendered
	}

	if report.Status == featureview.StatusReady {
		names, err := entryPointNames(key, report)
		if err != nil {
			log.Errorfc(ctx, "intermediateDataView: unusable report for %s/%s/%s: %v", jobID, fileID, key, err)
			message := "the render finished but its report could not be used"
			out.Status = featureview.StatusFailed
			out.Error = &message
			return out
		}
		out.Layers = i.layers(ctx, jobID, fileID, key, report.ViewLayers(), names)
		// Only vector tiles have a size limit, so the view's are its vector
		// tile layer's. A view without one answers null, not zero, so "nothing
		// was left out" is never claimed where nothing could have been.
		for _, layer := range out.Layers {
			if layer.Format == featureview.FormatVectorTiles {
				out.SizeLimitedFeatures = layer.SizeLimitedFeatures
				out.SizeLimitedTiles = layer.SizeLimitedTiles
			}
		}
	}

	return out
}

// layers resolves a ready view's layers to URLs a browser can open, served
// from names, the entry points the server's own layout gives them.
func (i *IntermediateDataView) layers(
	ctx context.Context,
	jobID id.JobID,
	fileID, key string,
	layers []featureview.ReportLayer,
	names []string,
) []interfaces.IntermediateDataViewLayer {
	out := make([]interfaces.IntermediateDataViewLayer, len(layers))
	for n, layer := range layers {
		// Drift between the two is worth seeing, but the server's layout wins.
		if layer.EntryPoint != "" && layer.EntryPoint != names[n] {
			log.Warnfc(ctx, "intermediateDataView: report for %s/%s/%s names entry point %q, serving %q",
				jobID, fileID, key, layer.EntryPoint, names[n])
		}
		out[n] = interfaces.IntermediateDataViewLayer{
			Format:           layer.Format,
			EntryPointURL:    i.file.GetFeatureViewURL(jobID.String(), fileID, names[n]),
			SelectedFeatures: layer.SelectedFeatures,
			RenderedFeatures: layer.RenderedFeatures,
		}
		if layer.Format == featureview.FormatVectorTiles {
			out[n].SizeLimitedFeatures = layer.SizeLimitedFeatures
			out[n].SizeLimitedTiles = layer.SizeLimitedTiles
		}
	}
	return out
}
