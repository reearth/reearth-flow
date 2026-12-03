package interactor

import (
	"context"
	"errors"
	"fmt"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/featureview"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// blockingViewWorker holds each render until the test lets it finish, and
// hands the test the context the render was given.
type blockingViewWorker struct {
	*viewFakeWorker
	started chan context.Context
	release chan struct{}
}

func (w *blockingViewWorker) RenderView(ctx context.Context, p gateway.RenderViewParam) (gateway.JobStatus, error) {
	w.started <- ctx
	<-w.release
	return w.viewFakeWorker.RenderView(ctx, p)
}

func (h *viewHarness) blockWorker() *blockingViewWorker {
	w := &blockingViewWorker{
		viewFakeWorker: h.worker,
		started:        make(chan context.Context, 1),
		release:        make(chan struct{}),
	}
	h.uc.cloudRunWorker = w
	return w
}

type panickingViewWorker struct{ *viewFakeWorker }

func (w *panickingViewWorker) RenderView(context.Context, gateway.RenderViewParam) (gateway.JobStatus, error) {
	panic("render blew up")
}

// scriptedClaims is the memory claims repo with failures and a hook the test
// can set, counting how often a live claim is looked for.
type scriptedClaims struct {
	repo.ViewRenderClaim
	findErr     error
	claimErr    error
	releaseErr  error
	beforeClaim func()
	afterFind   func()
	lookups     atomic.Int32
}

func (c *scriptedClaims) FindLive(ctx context.Context, view repo.ViewKey) (*repo.RenderClaim, error) {
	c.lookups.Add(1)
	if c.findErr != nil {
		return nil, c.findErr
	}
	live, err := c.ViewRenderClaim.FindLive(ctx, view)
	if c.afterFind != nil {
		c.afterFind()
	}
	return live, err
}

func (c *scriptedClaims) Claim(ctx context.Context, view repo.ViewKey, holder string, lifetime time.Duration) (bool, error) {
	if c.claimErr != nil {
		return false, c.claimErr
	}
	if c.beforeClaim != nil {
		c.beforeClaim()
	}
	return c.ViewRenderClaim.Claim(ctx, view, holder, lifetime)
}

func (c *scriptedClaims) Release(ctx context.Context, view repo.ViewKey, holder string) error {
	if c.releaseErr != nil {
		return c.releaseErr
	}
	return c.ViewRenderClaim.Release(ctx, view, holder)
}

func (h *viewHarness) scriptClaims() *scriptedClaims {
	c := &scriptedClaims{ViewRenderClaim: memory.NewViewRenderClaim()}
	h.uc.claims = c
	return c
}

// flickeringClaims shows a render in progress on every other look and never
// lets this request claim the view, as if renders elsewhere kept ending without
// a report.
type flickeringClaims struct {
	lookups int
	claims  int
}

func (c *flickeringClaims) FindLive(context.Context, repo.ViewKey) (*repo.RenderClaim, error) {
	c.lookups++
	if c.lookups%2 == 1 {
		return &repo.RenderClaim{StartedAt: time.Now(), ExpiresAt: time.Now().Add(time.Minute)}, nil
	}
	return nil, nil
}

func (c *flickeringClaims) Claim(context.Context, repo.ViewKey, string, time.Duration) (bool, error) {
	c.claims++
	return false, nil
}

func (c *flickeringClaims) Release(context.Context, repo.ViewKey, string) error { return nil }

func (h *viewHarness) view(req featureview.Request) repo.ViewKey {
	return repo.ViewKey{JobID: h.source.ID(), FileID: testFileID, Key: h.key(req)}
}

func (h *viewHarness) limitRenders() *usageCounter {
	usage := &usageCounter{}
	h.uc.planLimits = planLimits{policyChecker: &planChecker{}, usage: usage, now: time.Now}
	return usage
}

func readyGLB(key string) string {
	return `{"version":1,"status":"ready","shape":"gltf","format":"glb","row":42,
	  "selectedFeatures":1,"renderedFeatures":1,"scanned":43,"entryPoint":"` + key + `.glb"}`
}

type renderOutcome struct {
	got *interfaces.IntermediateDataViewResult
	err error
}

func (h *viewHarness) renderAsync(ctx context.Context, req featureview.Request) <-chan renderOutcome {
	out := make(chan renderOutcome, 1)
	go func() {
		got, err := h.render(ctx, req)
		out <- renderOutcome{got, err}
	}()
	return out
}

func TestIntermediateDataView_Render_KeepsRenderingAfterTheRequestEnds(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	w := h.blockWorker()
	w.writes = readyGLB(h.key(gltfReq(42)))
	view := h.view(gltfReq(42))
	slot := renderSlotKey(h.source.Workspace(), viewTestUser.ID())

	ctx, cancel := context.WithCancel(viewTestContext())
	out := h.renderAsync(ctx, gltfReq(42))
	renderCtx := <-w.started
	running := h.uc.renders.get(view)
	require.NotNil(t, running)

	cancel()
	res := <-out

	assert.ErrorIs(t, res.err, context.Canceled)
	assert.NoError(t, renderCtx.Err(), "the render does not stop with the request")
	live, err := h.uc.claims.FindLive(context.Background(), view)
	require.NoError(t, err)
	assert.NotNil(t, live, "the render keeps its claim")

	close(w.release)
	<-running.done

	assert.Equal(t, 1, h.worker.calls)
	assert.Equal(t, readyGLB(h.key(gltfReq(42))), h.file.report, "the render finished and left its report")
	assert.Zero(t, usage.counts[slot], "the slot is given back when the render ends")
	live, err = h.uc.claims.FindLive(context.Background(), view)
	require.NoError(t, err)
	assert.Nil(t, live)
	assert.Nil(t, h.uc.renders.get(view))
}

func TestIntermediateDataView_Render_HoldsTheSlotForTheWholeRender(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	w := h.blockWorker()
	w.writes = readyGLB(h.key(gltfReq(42)))
	slot := renderSlotKey(h.source.Workspace(), viewTestUser.ID())
	usage.counts = map[string]int64{slot: 1}

	ctx, cancel := context.WithCancel(viewTestContext())
	out := h.renderAsync(ctx, gltfReq(42))
	<-w.started
	running := h.uc.renders.get(h.view(gltfReq(42)))
	cancel()
	<-out

	// A render elsewhere and the background render fill the cap of two. The
	// deadline ends the request if it is wrongly admitted to the blocked worker.
	second, cancelSecond := context.WithTimeout(viewTestContext(), 2*time.Second)
	defer cancelSecond()
	_, err := h.render(second, gltfReq(7))
	assert.ErrorIs(t, err, interfaces.ErrConcurrentRenderLimit, "the background render still counts")

	close(w.release)
	<-running.done
	assert.Equal(t, int64(1), usage.counts[slot], "only the render elsewhere still counts")
}

func TestIntermediateDataView_Render_ASecondRequestJoinsTheRender(t *testing.T) {
	t.Parallel()

	tests := map[string]struct {
		setup func(h *viewHarness)
		check func(t *testing.T, h *viewHarness, res renderOutcome)
	}{
		"a finished view": {
			setup: func(h *viewHarness) { h.worker.writes = readyGLB(h.key(gltfReq(42))) },
			check: func(t *testing.T, _ *viewHarness, res renderOutcome) {
				require.NoError(t, res.err)
				assert.Equal(t, featureview.StatusReady, res.got.Status)
			},
		},
		"a full worker pool": {
			setup: func(h *viewHarness) {
				h.worker.status = gateway.JobStatusFailed
				h.worker.err = fmt.Errorf("cloudrunworker: render-view refused (http 429): %w", gateway.ErrWorkerBusy)
			},
			check: func(t *testing.T, _ *viewHarness, res renderOutcome) {
				assert.ErrorIs(t, res.err, interfaces.ErrViewWorkersBusy)
			},
		},
	}

	for name, tt := range tests {
		t.Run(name, func(t *testing.T) {
			t.Parallel()

			h := newViewHarness(t, job.StatusCompleted, true)
			usage := h.limitRenders()
			slot := renderSlotKey(h.source.Workspace(), viewTestUser.ID())
			// One render elsewhere and this one fill the cap of two, so a third
			// render would be refused.
			usage.counts = map[string]int64{slot: 1}
			w := h.blockWorker()
			tt.setup(h)

			first := h.renderAsync(viewTestContext(), gltfReq(42))
			<-w.started
			second := h.renderAsync(viewTestContext(), gltfReq(42))
			running := h.uc.renders.get(h.view(gltfReq(42)))
			require.Eventually(t, func() bool { return running.waiters.Load() == 2 }, time.Second, time.Millisecond)
			close(w.release)

			a, b := <-first, <-second
			tt.check(t, h, a)
			tt.check(t, h, b)
			assert.Equal(t, 1, h.worker.calls, "the second request waits for the first render")
			assert.Equal(t, a.got, b.got)
			assert.Equal(t, int64(1), usage.counts[slot], "only the render's own slot was taken and given back")
		})
	}
}

func TestIntermediateDataView_Render_JoinsARenderOnAnotherInstance(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	claims := h.scriptClaims()
	view := h.view(gltfReq(42))
	_, err := claims.Claim(context.Background(), view, "another instance", time.Minute)
	require.NoError(t, err)

	out := h.renderAsync(viewTestContext(), gltfReq(42))
	require.Eventually(t, func() bool { return claims.lookups.Load() >= 3 }, time.Second, time.Millisecond, "the request waits on the claim")
	h.file.report = readyGLB(view.Key)
	require.NoError(t, claims.Release(context.Background(), view, "another instance"))
	res := <-out

	require.NoError(t, res.err)
	assert.Equal(t, featureview.StatusReady, res.got.Status)
	assert.Zero(t, h.worker.calls)
	assert.Empty(t, usage.keys, "a request that joins takes no slot")
}

func TestIntermediateDataView_Render_JoinsARenderThatFilledTheCap(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	slot := renderSlotKey(h.source.Workspace(), viewTestUser.ID())
	// A render elsewhere and a render of this view that starts just after this
	// request looks for one fill the cap of two.
	usage.counts = map[string]int64{slot: 2}
	claims := h.scriptClaims()
	view := h.view(gltfReq(42))
	var once sync.Once
	claims.afterFind = func() {
		once.Do(func() {
			_, _ = claims.ViewRenderClaim.Claim(context.Background(), view, "another instance", time.Minute)
		})
	}

	out := h.renderAsync(viewTestContext(), gltfReq(42))
	require.Eventually(t, func() bool { return claims.lookups.Load() >= 3 }, time.Second, time.Millisecond, "the refused request waits on the claim")
	h.file.report = readyGLB(view.Key)
	require.NoError(t, claims.ViewRenderClaim.Release(context.Background(), view, "another instance"))
	res := <-out

	require.NoError(t, res.err)
	assert.Equal(t, featureview.StatusReady, res.got.Status)
	assert.Zero(t, h.worker.calls)
	assert.Equal(t, int64(2), usage.counts[slot], "the refused slot was given back")
}

func TestIntermediateDataView_Render_AnswersAJoinedFailureWithoutRetrying(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	claims := h.scriptClaims()
	view := h.view(gltfReq(42))
	_, err := claims.Claim(context.Background(), view, "another instance", time.Minute)
	require.NoError(t, err)

	out := h.renderAsync(viewTestContext(), gltfReq(42))
	require.Eventually(t, func() bool { return claims.lookups.Load() >= 3 }, time.Second, time.Millisecond)
	h.file.report = `{"version":1,"status":"failed","shape":"gltf","row":42,
	  "selectedFeatures":0,"renderedFeatures":0,"scanned":0,"error":"the render ran out of time"}`
	require.NoError(t, claims.Release(context.Background(), view, "another instance"))
	res := <-out

	require.NoError(t, res.err)
	assert.Equal(t, featureview.StatusFailed, res.got.Status)
	assert.Zero(t, h.worker.calls)
}

func TestIntermediateDataView_Render_RendersOnceWhenAJoinedRenderLeftNoReport(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	h.worker.writes = readyGLB(h.key(gltfReq(42)))
	// A claim whose holder stopped expires without being released.
	_, err := h.uc.claims.Claim(context.Background(), h.view(gltfReq(42)), "a stopped instance", 30*time.Millisecond)
	require.NoError(t, err)

	got, err := h.render(viewTestContext(), gltfReq(42))

	require.NoError(t, err)
	assert.Equal(t, featureview.StatusReady, got.Status)
	assert.Equal(t, 1, h.worker.calls)
}

func TestIntermediateDataView_Render_RetriesAJoinOnlyOnce(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	claims := &flickeringClaims{}
	h.uc.claims = claims

	_, err := h.render(viewTestContext(), gltfReq(42))

	require.Error(t, err)
	assert.NotContains(t, err.Error(), "joined", "the detail is logged, not returned")
	assert.Equal(t, 4, claims.lookups, "two joins, each ending in one look that finds the claim gone")
	assert.Zero(t, claims.claims)
	assert.Zero(t, h.worker.calls)
}

func TestIntermediateDataView_Render_GivesItsSlotBackWhenAnotherRenderWinsTheClaim(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	claims := h.scriptClaims()
	view := h.view(gltfReq(42))
	var released atomic.Bool
	claims.beforeClaim = func() {
		_, _ = claims.ViewRenderClaim.Claim(context.Background(), view, "another instance", time.Minute)
		go func() {
			for claims.lookups.Load() < 3 {
				time.Sleep(time.Millisecond)
			}
			h.file.report = readyGLB(view.Key)
			released.Store(true)
			_ = claims.ViewRenderClaim.Release(context.Background(), view, "another instance")
		}()
	}

	got, err := h.render(viewTestContext(), gltfReq(42))

	require.NoError(t, err)
	assert.True(t, released.Load())
	assert.Equal(t, featureview.StatusReady, got.Status)
	assert.Zero(t, h.worker.calls)
	assert.Zero(t, usage.counts[renderSlotKey(h.source.Workspace(), viewTestUser.ID())])
}

func TestIntermediateDataView_Render_ReusesAViewFinishedBeforeItsClaim(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	claims := h.scriptClaims()
	key := h.key(gltfReq(42))
	claims.beforeClaim = func() { h.file.report = readyGLB(key) }

	got, err := h.render(viewTestContext(), gltfReq(42))

	require.NoError(t, err)
	assert.Equal(t, featureview.StatusReady, got.Status)
	assert.Zero(t, h.worker.calls)
	assert.Zero(t, h.file.reportDeletes, "the finished view's report is kept")
}

func TestIntermediateDataView_Render_ReleasesEverythingWhenTheRenderPanics(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	h.uc.cloudRunWorker = &panickingViewWorker{h.worker}

	_, err := h.render(viewTestContext(), gltfReq(42))

	require.Error(t, err)
	assert.NotContains(t, err.Error(), "blew up")
	live, err := h.uc.claims.FindLive(context.Background(), h.view(gltfReq(42)))
	require.NoError(t, err)
	assert.Nil(t, live)
	assert.Zero(t, usage.counts[renderSlotKey(h.source.Workspace(), viewTestUser.ID())])
}

func TestIntermediateDataView_Render_FailsWhenClaimsCannotBeRead(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	h.scriptClaims().findErr = errors.New("postgres: connection reset")

	_, err := h.render(viewTestContext(), gltfReq(42))

	require.Error(t, err)
	assert.NotContains(t, err.Error(), "connection reset")
	assert.Zero(t, h.worker.calls)
	assert.Empty(t, usage.keys, "no slot is taken")
}

func TestIntermediateDataView_Render_GivesItsSlotBackWhenTheClaimFails(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	usage := h.limitRenders()
	h.scriptClaims().claimErr = errors.New("postgres: connection reset")

	_, err := h.render(viewTestContext(), gltfReq(42))

	require.Error(t, err)
	assert.Zero(t, h.worker.calls)
	assert.Zero(t, usage.counts[renderSlotKey(h.source.Workspace(), viewTestUser.ID())])
}

func TestIntermediateDataView_Render_AnswersEvenWhenTheClaimCannotBeReleased(t *testing.T) {
	t.Parallel()

	h := newViewHarness(t, job.StatusCompleted, true)
	h.worker.writes = readyGLB(h.key(gltfReq(42)))
	h.scriptClaims().releaseErr = errors.New("postgres: connection reset")

	got, err := h.render(viewTestContext(), gltfReq(42))

	require.NoError(t, err)
	assert.Equal(t, featureview.StatusReady, got.Status)
}
