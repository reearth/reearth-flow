package redis

import (
	"context"
	"errors"
	"sync/atomic"
	"testing"
	"time"

	goredis "github.com/redis/go-redis/v9"
	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
)

// addOwn appends an entry to room's stream as if this relay had published it.
func addOwn(t *testing.T, c *goredis.Client, r *Relay, room, msgType string, data []byte) {
	t.Helper()
	if err := c.XAdd(context.Background(), &goredis.XAddArgs{Stream: streamKey(room), Values: xaddValues(msgType, data, r.clientID)}).Err(); err != nil {
		t.Fatalf("XADD: %v", err)
	}
}

func addForeign(t *testing.T, c *goredis.Client, room string, data []byte) {
	t.Helper()
	if err := c.XAdd(context.Background(), &goredis.XAddArgs{Stream: streamKey(room), Values: xaddValues(msgTypeSync, data, 424242)}).Err(); err != nil {
		t.Fatalf("XADD: %v", err)
	}
}

func injectedKind(s *fakeSink, kind cluster.Kind, data []byte) bool {
	for _, in := range s.snapshot() {
		if in.Kind == kind && string(in.Data) == string(data) {
			return true
		}
	}
	return false
}

// TestCatchUp_AppliesOwnSyncEntries: a room loaded from storage can lack this
// instance's own earlier updates, and the stream is where it gets them.
func TestCatchUp_AppliesOwnSyncEntries(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-catchup"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	addOwn(t, c, relay, room, msgTypeSync, []byte{7})

	relay.RoomActivated(room)
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	if !injectedKind(sink, cluster.KindSync, []byte{7}) {
		t.Error("catch-up skipped this instance's own sync entry")
	}
}

// TestCatchUp_SkipsOwnAwarenessEntries: re-applying this instance's own
// presence would bring back clients that left with the room it replaces.
func TestCatchUp_SkipsOwnAwarenessEntries(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-awareness"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	addOwn(t, c, relay, room, msgTypeAwareness, []byte{5, 5})

	relay.RoomActivated(room)
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	if injectedKind(sink, cluster.KindAwareness, []byte{5, 5}) {
		t.Error("catch-up applied this instance's own awareness entry")
	}
}

// TestLiveLoop_AppliesOwnSyncInsideWindow: a retiring room's last update can
// reach the stream after its replacement's replay has read it.
func TestLiveLoop_AppliesOwnSyncInsideWindow(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-window"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	relay.RoomActivated(room)
	relay.RoomActivated(room) // a replacement activated onto the live state
	t.Cleanup(func() { relay.RoomDeactivated(room); relay.RoomDeactivated(room) })
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}

	addOwn(t, c, relay, room, msgTypeSync, []byte{8})
	waitFor(t, 3*time.Second, func() bool { return injectedKind(sink, cluster.KindSync, []byte{8}) })
}

// TestLiveLoop_AppliesOwnSyncAfterAPartialDeactivate: the retiring room's
// deactivation opens the window too, since its lane drains after it.
func TestLiveLoop_AppliesOwnSyncAfterAPartialDeactivate(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-partial"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	relay.RoomActivated(room)
	relay.RoomActivated(room)
	t.Cleanup(func() { relay.RoomDeactivated(room) })
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	relay.mu.Lock()
	relay.rooms[room].selfApplyUntil = time.Time{} // the activation's window has passed
	relay.mu.Unlock()
	// Let the reader's blocking read time out and start another with the window
	// closed, so the deactivation below opens it while that read waits.
	time.Sleep(readBlock + 200*time.Millisecond)

	relay.RoomDeactivated(room)
	addOwn(t, c, relay, room, msgTypeSync, []byte{11})
	waitFor(t, 3*time.Second, func() bool { return injectedKind(sink, cluster.KindSync, []byte{11}) })
}

// TestLiveLoop_SkipsOwnSyncOutsideWindow: a room with a single activation
// already holds its own updates.
func TestLiveLoop_SkipsOwnSyncOutsideWindow(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-no-window"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	relay.RoomActivated(room)
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}

	addOwn(t, c, relay, room, msgTypeSync, []byte{9})
	addForeign(t, c, room, []byte{10})
	waitFor(t, 3*time.Second, func() bool { return injectedKind(sink, cluster.KindSync, []byte{10}) })
	if injectedKind(sink, cluster.KindSync, []byte{9}) {
		t.Error("the live reader applied its own entry with no replacement in progress")
	}
}

// TestRoomActivated_OverAnEvictingStateOpensTheWindow: the usual replacement
// order is the last peer leaving (the state starts evicting) and then a
// reconnect, so the replacement gets a fresh state; the retiring room's late
// updates still reach the stream after the replacement's catch-up.
func TestRoomActivated_OverAnEvictingStateOpensTheWindow(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-over-evicting"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	relay.RoomActivated(room)
	relay.mu.Lock()
	old := relay.rooms[room]
	old.evicting = true // its RoomDeactivated is under way
	relay.mu.Unlock()
	t.Cleanup(func() { old.cancel(); old.wg.Wait() })

	relay.RoomActivated(room)
	t.Cleanup(func() { relay.RoomDeactivated(room) })
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	addOwn(t, c, relay, room, msgTypeSync, []byte{12})
	waitFor(t, 3*time.Second, func() bool { return injectedKind(sink, cluster.KindSync, []byte{12}) })
}

// TestLiveLoop_SkipsOwnSyncForAnAbsentRoom: Inject loads a room that is not
// resident, so applying this instance's own echo would bring back a room that
// is being torn down; the next room's catch-up applies the entry instead.
func TestLiveLoop_SkipsOwnSyncForAnAbsentRoom(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-absent"
	sink := &fakeSink{}
	relay := startedRelay(t, ctx, mr.Addr(), sink)
	relay.RoomActivated(room)
	relay.RoomActivated(room) // the window is open
	t.Cleanup(func() { relay.RoomDeactivated(room); relay.RoomDeactivated(room) })
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	sink.mu.Lock()
	sink.absent = true // the room has left ygo's resident set
	sink.mu.Unlock()

	addOwn(t, c, relay, room, msgTypeSync, []byte{13})
	addForeign(t, c, room, []byte{14})
	waitFor(t, 3*time.Second, func() bool { return injectedKind(sink, cluster.KindSync, []byte{14}) })
	if injectedKind(sink, cluster.KindSync, []byte{13}) {
		t.Error("the live reader applied its own entry to a room that is not resident")
	}
}

// residentSink is a scriptedSink whose rooms are resident, so own entries apply.
type residentSink struct{ *scriptedSink }

func (residentSink) GetDoc(string) *crdt.Doc { return crdt.New() }

// failXRead fails XREAD commands while on is set.
type failXRead struct{ on atomic.Bool }

func (f *failXRead) DialHook(next goredis.DialHook) goredis.DialHook { return next }

func (f *failXRead) ProcessHook(next goredis.ProcessHook) goredis.ProcessHook {
	return func(ctx context.Context, cmd goredis.Cmder) error {
		if f.on.Load() && cmd.Name() == "xread" {
			return errors.New("injected XREAD failure")
		}
		return next(ctx, cmd)
	}
}

func (f *failXRead) ProcessPipelineHook(next goredis.ProcessPipelineHook) goredis.ProcessPipelineHook {
	return next
}

// windowRelay starts a clocked relay holding room with the own-entry window
// open, as a replacement activated onto the live state leaves it. Hooks are
// installed before the relay starts: AddHook is unsafe while the client is in use.
func windowRelay(t *testing.T, ctx context.Context, addr, room string, sink cluster.Sink, hooks ...goredis.Hook) (*Relay, *fakeClock) {
	t.Helper()
	relay, clk := clockedRelay(t, addr)
	for _, h := range hooks {
		relay.client.AddHook(h)
	}
	if err := relay.Start(ctx, sink); err != nil {
		t.Fatalf("Start: %v", err)
	}
	relay.RoomActivated(room)
	relay.RoomActivated(room)
	t.Cleanup(func() { relay.RoomDeactivated(room); relay.RoomDeactivated(room) })
	if err := relay.WaitCaughtUp(ctx, room); err != nil {
		t.Fatalf("WaitCaughtUp: %v", err)
	}
	return relay, clk
}

// TestLiveLoop_KeepsAHeldOwnEntryEligibleAfterTheWindow: an own entry the room
// could not take yet was skipped, never applied, once the window closed while
// the reader was still retrying it.
func TestLiveLoop_KeepsAHeldOwnEntryEligibleAfterTheWindow(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-held"
	sink := residentSink{newScriptedSink()}
	// An empty V1 update, so the failures are the room's and the entry is retried.
	sink.failWith["\x00\x00"] = []error{errors.New("gcs: load failed"), errors.New("gcs: load failed")}
	relay, clk := windowRelay(t, ctx, mr.Addr(), room, sink)

	addOwn(t, c, relay, room, msgTypeSync, []byte{0, 0})
	waitFor(t, 3*time.Second, func() bool { return sink.tries("\x00\x00") >= 1 })
	clk.advance(selfReplayWindow + time.Second)
	waitFor(t, 5*time.Second, func() bool { return sink.timesApplied("\x00\x00") == 1 })
}

// TestLiveLoop_AppliesAnOwnEntryAReadOutageHeldPastTheWindow: an own entry
// published inside the window, which the reader could not read until after it
// closed, was skipped.
func TestLiveLoop_AppliesAnOwnEntryAReadOutageHeldPastTheWindow(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "own-outage"
	sink := residentSink{newScriptedSink()}
	hook := &failXRead{}
	relay, clk := windowRelay(t, ctx, mr.Addr(), room, sink, hook)
	hook.on.Store(true)
	time.Sleep(readBlock + 200*time.Millisecond) // the reader's next XREAD fails

	addOwn(t, c, relay, room, msgTypeSync, []byte{15})
	clk.advance(selfReplayWindow + time.Second)
	hook.on.Store(false)
	waitFor(t, 5*time.Second, func() bool { return sink.timesApplied("\x0f") == 1 })

	// The window is settled once the cursor passes it: a later own entry is not
	// applied again.
	addOwn(t, c, relay, room, msgTypeSync, []byte{16})
	addForeign(t, c, room, []byte{17})
	waitFor(t, 3*time.Second, func() bool { return sink.timesApplied("\x11") == 1 })
	if sink.tries("\x10") != 0 {
		t.Error("the live reader applied an own entry published after the window settled")
	}
}

// TestReplayIfAsked_WaitsBeforeAskingAgain: a failed replay returned at once,
// and the live read returns at once while entries follow the cursor, so each new
// entry restarted a full rescan up to the failing one.
func TestReplayIfAsked_WaitsBeforeAskingAgain(t *testing.T) {
	t.Parallel()
	c, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "replay-pace"
	sink := residentSink{newScriptedSink()}
	sink.failWith["\x00\x00"] = []error{errors.New("gcs: load failed")}
	relay := mustRelay(t, mr.Addr())
	t.Cleanup(func() { _ = relay.Close() })
	addOwn(t, c, relay, room, msgTypeSync, []byte{0, 0})
	rs := &roomState{replay: true, lastID: "0", replayed: make(chan struct{})}

	start := time.Now()
	if relay.replayIfAsked(ctx, room, rs, sink) {
		t.Fatal("replayIfAsked reported a shutdown")
	}
	if took := time.Since(start); took < readBackoff {
		t.Errorf("a failed replay returned after %v, want at least readBackoff (%v)", took, readBackoff)
	}
	relay.mu.Lock()
	again := rs.replay
	relay.mu.Unlock()
	if !again {
		t.Error("a failed replay did not ask to be run again")
	}
}
