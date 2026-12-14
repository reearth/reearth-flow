package redis

import (
	"context"
	"errors"
	"strconv"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	goredis "github.com/redis/go-redis/v9"
)

// fakeClock is a settable relay clock.
type fakeClock struct {
	mu  sync.Mutex
	cur time.Time
}

func (c *fakeClock) now() time.Time {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.cur
}

func (c *fakeClock) advance(d time.Duration) {
	c.mu.Lock()
	c.cur = c.cur.Add(d)
	c.mu.Unlock()
}

func clockedRelay(t *testing.T, addr string) (*Relay, *fakeClock) {
	t.Helper()
	r := mustRelay(t, addr)
	t.Cleanup(func() { _ = r.Close() })
	clk := &fakeClock{cur: time.Unix(1_800_000_000, 0)}
	r.now = clk.now
	return r, clk
}

func fenceField(t *testing.T, r *Relay, room string) (string, bool) {
	t.Helper()
	v, err := r.client.HGet(context.Background(), loadsKey(room), strconv.FormatUint(r.clientID, 10)).Result()
	if err != nil {
		return "", false
	}
	return v, true
}

func TestLoadFence_SetsAndClearsRedisField(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-set"

	done := r.LoadStarting(ctx, room)
	v, ok := fenceField(t, r, room)
	if !ok {
		t.Fatal("a load did not write its fence")
	}
	// While the load reads storage its fence runs to the cap; once it has, the
	// fence lasts loadFenceTTL unless a pass refreshes it.
	if want := strconv.FormatInt(clk.now().Add(loadFenceMax).Unix(), 10); v != want {
		t.Errorf("fence deadline during the load %s, want %s", v, want)
	}
	done(nil)
	if v, _ := fenceField(t, r, room); v != strconv.FormatInt(clk.now().Add(loadFenceTTL).Unix(), 10) {
		t.Errorf("fence deadline after the load %s, want now + loadFenceTTL", v)
	}
	if !r.localFenceLive(room) {
		t.Fatal("a load that succeeded stopped fencing before any pass")
	}

	snap := r.passBegin(room)
	r.passEnd(ctx, room, snap)
	if r.localFenceLive(room) {
		t.Error("a completed pass did not clear the local fence")
	}
	if _, ok := fenceField(t, r, room); ok {
		t.Error("a completed pass did not clear the redis fence")
	}
}

func TestLoadFence_LoadErrorDropsFence(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, _ := clockedRelay(t, mr.Addr())
	const room = "fence-err"

	r.LoadStarting(context.Background(), room)(errors.New("gcs: load failed"))
	if r.localFenceLive(room) {
		t.Error("a failed load kept its local fence")
	}
	if _, ok := fenceField(t, r, room); ok {
		t.Error("a failed load kept its redis fence")
	}
}

func TestLoadFence_ExpiresWithoutPass(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-expire"

	r.LoadStarting(ctx, room)(nil)
	clk.advance(loadFenceTTL - time.Second)
	if !r.localFenceLive(room) {
		t.Fatal("the fence expired early")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || !fenced {
		t.Fatalf("redis fence before its deadline: fenced=%v err=%v", fenced, err)
	}
	clk.advance(2 * time.Second)
	if r.localFenceLive(room) {
		t.Error("a load whose room never activated kept fencing past its deadline")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || fenced {
		t.Errorf("redis fence past its deadline: fenced=%v err=%v", fenced, err)
	}
}

// TestLoadFence_RefreshOutlivesTheCapWhilePassesAreTried: a pass that keeps
// failing still owes the room the entries it lacks, so its fence must not lapse
// at loadFenceMax; it lapses only once nothing refreshes it.
func TestLoadFence_RefreshOutlivesTheCapWhilePassesAreTried(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-cap"

	r.LoadStarting(ctx, room)(nil)
	for elapsed := time.Minute; elapsed <= loadFenceMax+5*time.Minute; elapsed += time.Minute {
		clk.advance(time.Minute)
		r.passRefresh(ctx, room)
	}
	if !r.localFenceLive(room) {
		t.Fatal("a fence lapsed past loadFenceMax while passes were still being tried")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || !fenced {
		t.Fatalf("redis fence past loadFenceMax while refreshed: fenced=%v err=%v", fenced, err)
	}
	clk.advance(loadFenceTTL + time.Second) // nothing refreshes it any more
	if r.localFenceLive(room) {
		t.Error("a fence nothing refreshed outlived loadFenceTTL")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || fenced {
		t.Errorf("redis fence nothing refreshed: fenced=%v err=%v", fenced, err)
	}
}

// TestLoadFence_PassSkipsALoadStillReading: a pass that began while a load was
// still reading storage may have read the stream before the load's snapshot, so
// it must not clear that load's fence, even once the load finishes during it.
func TestLoadFence_PassSkipsALoadStillReading(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-reading"

	r.LoadStarting(ctx, room)(nil) // finished before the pass
	done := r.LoadStarting(ctx, room)
	covered := r.passBegin(room)
	done(nil) // finishes during the pass
	r.passEnd(ctx, room, covered)
	if !r.localFenceLive(room) {
		t.Fatal("a pass cleared a load that was still reading storage when it began")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || !fenced {
		t.Fatalf("redis fence of a load the pass did not cover: fenced=%v err=%v", fenced, err)
	}
	r.passEnd(ctx, room, r.passBegin(room))
	if r.localFenceLive(room) {
		t.Error("a pass that began after the load finished left its fence")
	}
}

func TestLoadFence_PassCoversOnlyEarlierLoads(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, _ := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-cover"

	r.LoadStarting(ctx, room)(nil)
	first := r.passBegin(room)
	r.LoadStarting(ctx, room)(nil) // starts after the pass began
	r.passEnd(ctx, room, first)
	if !r.localFenceLive(room) {
		t.Fatal("a pass cleared a load that started after it began")
	}
	if _, ok := fenceField(t, r, room); !ok {
		t.Fatal("the redis fence was cleared while a load was still pending")
	}
	second := r.passBegin(room)
	r.passEnd(ctx, room, second)
	if r.localFenceLive(room) {
		t.Error("a pass that began after both loads left a fence")
	}
	if got := r.loadGen(room); got != 2 {
		t.Errorf("loadGen = %d, want 2", got)
	}
}

func TestLoadFence_RedisDownStillFencesLocally(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, _ := clockedRelay(t, mr.Addr())
	const room = "fence-down"
	mr.Close()

	start := time.Now()
	done := r.LoadStarting(context.Background(), room)
	if took := time.Since(start); took > loadFenceWriteTimeout+time.Second {
		t.Errorf("a fence write to a dead redis held the load %v", took)
	}
	done(nil)
	if !r.localFenceLive(room) {
		t.Error("a load with no redis lost its local fence")
	}
}

// TestLoadFence_LongLoadStaysFenced: a load that takes longer than the TTL is
// still reading storage, and nothing has covered it yet.
func TestLoadFence_LongLoadStaysFenced(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-long-load"

	done := r.LoadStarting(ctx, room)
	clk.advance(3 * time.Minute)
	if !r.localFenceLive(room) {
		t.Fatal("a load still in progress lost its local fence")
	}
	if fenced, err := loadFenced(ctx, c, room, clk.now().Unix()); err != nil || !fenced {
		t.Fatalf("a load still in progress lost its redis fence: fenced=%v err=%v", fenced, err)
	}
	done(nil)
	clk.advance(time.Minute)
	if !r.localFenceLive(room) {
		t.Fatal("a load that just finished is not fenced until its pass")
	}
	clk.advance(loadFenceTTL)
	if r.localFenceLive(room) {
		t.Error("a finished load's fence outlived loadFenceTTL with nothing refreshing it")
	}
}

// TestLoadFence_RunningPassKeepsALaterLoadFenced: a replacement's replay waits
// behind a pass the reader is already running; that pass must keep the newer
// load fenced, though it does not clear it.
func TestLoadFence_RunningPassKeepsALaterLoadFenced(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, clk := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-queued"

	r.LoadStarting(ctx, room)(nil)
	snap := r.passBegin(room)
	r.LoadStarting(ctx, room)(nil)
	for i := 0; i < 5; i++ {
		clk.advance(time.Minute)
		r.passRefresh(ctx, room)
	}
	r.passEnd(ctx, room, snap)
	if !r.localFenceLive(room) {
		t.Error("a load waiting behind a long pass lost its fence")
	}
}

// TestLoadFence_DropRacingALoadKeepsItsFence: a room's fence state can be
// dropped (its relay state torn down) just as a load of it begins.
func TestLoadFence_DropRacingALoadKeepsItsFence(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, _ := clockedRelay(t, mr.Addr())
	ctx := context.Background()
	const room = "fence-drop-race"
	r.LoadStarting(ctx, room)(errors.New("prime the fence state"))

	var once sync.Once
	r.beforeFenceIO = func() {
		once.Do(func() {
			r.mu.Lock()
			r.dropFenceIfIdleLocked(room)
			r.mu.Unlock()
		})
	}
	r.LoadStarting(ctx, room)(nil)
	if !r.localFenceLive(room) {
		t.Error("a load whose fence state was dropped as it began is not fenced")
	}
	if _, ok := fenceField(t, r, room); !ok {
		t.Error("a load whose fence state was dropped as it began has no redis fence")
	}
}

// failFenceWrite fails the fence's HSET pipelines while on is set.
type failFenceWrite struct {
	on     atomic.Bool
	failed atomic.Int64
}

func (f *failFenceWrite) DialHook(next goredis.DialHook) goredis.DialHook { return next }

func (f *failFenceWrite) ProcessHook(next goredis.ProcessHook) goredis.ProcessHook { return next }

func (f *failFenceWrite) ProcessPipelineHook(next goredis.ProcessPipelineHook) goredis.ProcessPipelineHook {
	return func(ctx context.Context, cmds []goredis.Cmder) error {
		if f.on.Load() {
			for _, c := range cmds {
				if c.Name() == "hset" {
					f.failed.Add(1)
					return errors.New("injected fence write failure")
				}
			}
		}
		return next(ctx, cmds)
	}
}

// TestLoadFence_RetriesAFailedWriteUntilItLands: a fence whose write failed
// was only logged, so other instances never saw the load.
func TestLoadFence_RetriesAFailedWriteUntilItLands(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r, _ := clockedRelay(t, mr.Addr())
	hook := &failFenceWrite{}
	hook.on.Store(true)
	r.client.AddHook(hook)
	const room = "fence-retry"

	done := r.LoadStarting(context.Background(), room)
	if _, ok := fenceField(t, r, room); ok {
		t.Fatal("setup: the fence write did not fail")
	}
	waitFor(t, 3*time.Second, func() bool { return hook.failed.Load() >= 3 })
	hook.on.Store(false)
	waitFor(t, 3*time.Second, func() bool { _, ok := fenceField(t, r, room); return ok })
	done(nil)
	r.mu.Lock()
	f := r.fences[room]
	unadvertised, retrying := f.unadvertised, f.retrying
	r.mu.Unlock()
	if unadvertised || retrying {
		t.Errorf("unadvertised=%v retrying=%v after the write landed", unadvertised, retrying)
	}
}

// TestLoadFence_CloseStopsTheRetry: a fence Redis never takes must not hold up
// Close.
func TestLoadFence_CloseStopsTheRetry(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	r := mustRelay(t, mr.Addr())
	hook := &failFenceWrite{}
	hook.on.Store(true)
	r.client.AddHook(hook)
	r.LoadStarting(context.Background(), "fence-close")
	waitFor(t, 3*time.Second, func() bool { return hook.failed.Load() >= 2 })

	start := time.Now()
	if err := r.Close(); err != nil {
		t.Fatalf("Close: %v", err)
	}
	if took := time.Since(start); took > loadFenceWriteTimeout+time.Second {
		t.Errorf("Close took %v with a fence retry running", took)
	}
}
