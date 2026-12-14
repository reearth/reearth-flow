package server

import (
	"context"
	"runtime"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
	ygsync "github.com/reearth/ygo/sync"

	"github.com/reearth/reearth-flow/websocket-go/internal/pg"
	redisrelay "github.com/reearth/reearth-flow/websocket-go/internal/redis"
	"github.com/reearth/reearth-flow/websocket-go/internal/relaypolicy"
)

// Both production relays report lost updates: AttachRedisRelay finds this by
// assertion.
var (
	_ gapTaker = (*redisrelay.Relay)(nil)
	_ gapTaker = (*pg.Relay)(nil)
)

// lossyRelay is the real Redis relay with chosen outbound sync updates dropped,
// so the other instances miss an edit the stream never had.
type lossyRelay struct {
	*redisrelay.Relay
	dropOut  atomic.Int32 // outbound sync updates still to drop
	keepLost atomic.Bool  // hand dropped updates to the republish, as the relay does its own

	mu   sync.Mutex
	lost relaypolicy.Lost
}

// lose records update as one the relay failed to deliver.
func (l *lossyRelay) lose(update []byte) {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.lost.Add(cluster.KindSync, update)
}

func lossy(out **lossyRelay) func(*redisrelay.Relay) cluster.Relay {
	return func(r *redisrelay.Relay) cluster.Relay {
		*out = &lossyRelay{Relay: r}
		return *out
	}
}

// takeOne consumes one of n, reporting whether there was one.
func takeOne(n *atomic.Int32) bool {
	for {
		v := n.Load()
		if v <= 0 {
			return false
		}
		if n.CompareAndSwap(v, v-1) {
			return true
		}
	}
}

func (l *lossyRelay) Publish(ctx context.Context, out cluster.Outbound) error {
	if out.Kind == cluster.KindSync && takeOne(&l.dropOut) {
		if l.keepLost.Load() {
			l.lose(append([]byte(nil), out.Data...))
		}
		return nil
	}
	return l.Relay.Publish(ctx, out)
}

func (l *lossyRelay) TakeOutboundGap(room string) (relaypolicy.Lost, bool) {
	l.mu.Lock()
	if l.lost.Any() {
		defer l.mu.Unlock()
		return l.lost.Take(), true
	}
	l.mu.Unlock()
	return l.Relay.TakeOutboundGap(room)
}

func (p *lcInstance) parked() bool {
	doc := p.s.ws.GetDoc(lifecycleRoom)
	return doc != nil && isParked(doc)
}

// heal runs one heal pass, as the periodic sync does, and waits for it.
func (p *lcInstance) heal(t *testing.T) {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	p.s.healRooms(ctx)
	p.s.heals.waitIdle(ctx)
	if ctx.Err() != nil {
		t.Fatal("a heal never finished")
	}
}

// countLoads counts the stored-state reads s makes from now on.
func countLoads(s *Server) *atomic.Int32 {
	var n atomic.Int32
	inner := s.stored
	s.stored = func(ctx context.Context, room string) ([]byte, error) {
		n.Add(1)
		return inner(ctx, room)
	}
	return &n
}

// storedText is the room's text as storage holds it.
func storedText(t *testing.T, s *Server) string {
	t.Helper()
	state, err := s.stored(context.Background(), lifecycleRoom)
	if err != nil {
		t.Fatal(err)
	}
	doc := crdt.New()
	if len(state) > 0 {
		if err := crdt.ApplyUpdateV1(doc, state, nil); err != nil {
			t.Fatal(err)
		}
	}
	return doc.GetText("content").ToString()
}

// missedEdit is two instances where B's relay never wrote x, so only storage
// has it, and a later edit that builds on x parks on A and in alice's tab.
type missedEdit struct {
	A, B  *lcInstance
	alice *lcTab
	loads *atomic.Int32
}

func missEdit(t *testing.T) missedEdit {
	t.Helper()
	e := newLCEnv(t)
	var lr *lossyRelay
	A := e.instance("A", testConfig())
	B := e.instanceWith("B", testConfig(), lossy(&lr))
	alice := openLCTab(t, A, "alice", 101)
	bob := openLCTab(t, B, "bob", 202)
	t.Cleanup(func() { runtime.KeepAlive(bob) })
	bob.insertText("b1 ")
	waitFor(t, "b1 on A", func() bool { return strings.Contains(A.text(), "b1 ") })

	lr.dropOut.Store(1)
	bob.insertText("x")
	waitFor(t, "B's relay to drop x", func() bool { return lr.dropOut.Load() == 0 })
	waitFor(t, "x in storage", func() bool { return strings.Contains(storedText(t, A.s), "x") })
	bob.insertText("y")
	waitFor(t, "y to park on A", A.parked)
	if strings.Contains(A.text(), "x") {
		t.Fatal("A's copy has x; the test exercises nothing")
	}
	return missedEdit{A: A, B: B, alice: alice, loads: countLoads(A.s)}
}

// healed checks that A's copy and alice's tab match B's copy.
func (m missedEdit) healed(t *testing.T) {
	t.Helper()
	if m.A.parked() {
		t.Fatal("A's copy is still parked after the heal")
	}
	want := m.B.text()
	if got := m.A.text(); got != want {
		t.Fatalf("A's copy = %q, want %q", got, want)
	}
	if !waitForText(t, m.alice.e2eClient, "content", want) {
		t.Fatalf("alice's tab = %q, want %q", m.alice.doc.GetText("content").ToString(), want)
	}
}

// TestHeal_FoldsAnEditTheStreamNeverHad: the stored state heals A's copy and
// reaches alice's tab, with one storage read.
func TestHeal_FoldsAnEditTheStreamNeverHad(t *testing.T) {
	t.Parallel()
	m := missEdit(t)
	m.A.heal(t)
	m.healed(t)
	if n := m.loads.Load(); n != 1 {
		t.Fatalf("the heal read storage %d times, want 1", n)
	}
}

// TestPeriodicSync_HealsAParkedCopy: the periodic sync heals, without a call
// from anywhere else.
func TestPeriodicSync_HealsAParkedCopy(t *testing.T) {
	t.Parallel()
	m := missEdit(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	go m.A.s.StartPeriodicSync(ctx, 50*time.Millisecond)
	if !within(10*time.Second, func() bool { return !m.A.parked() }) {
		t.Fatal("the periodic sync never healed A's copy")
	}
	m.healed(t)
}

// TestHeal_BacksOffWhileTheMissingEditExistsNowhere: carol's tab sends an edit
// that builds on one it never sent, so neither the relay nor storage can heal
// the copy. Heals back off from 30 s to 15 min and start afresh once healed.
func TestHeal_BacksOffWhileTheMissingEditExistsNowhere(t *testing.T) {
	t.Parallel()
	e := newLCEnv(t)
	A := e.instance("A", testConfig())
	var clock atomic.Int64
	clock.Store(time.Date(2026, 11, 26, 0, 0, 0, 0, time.UTC).UnixNano())
	A.s.heals.now = func() time.Time { return time.Unix(0, clock.Load()) }
	advance := func(d time.Duration) { clock.Add(int64(d)) }
	loads := countLoads(A.s)

	carol := openLCTab(t, A, "carol", 303)
	defer runtime.KeepAlive(carol)
	carol.insertText("c1 ")
	waitFor(t, "c1 on A", func() bool { return strings.Contains(A.text(), "c1 ") })
	txt := carol.doc.GetText("content")
	carol.doc.Transact(func(txn *crdt.Transaction) { txt.Insert(txn, txt.Len(), "m", nil) }) // never sent
	carol.insertText("n")
	waitFor(t, "n to park on A", A.parked)

	expect := func(when string, want int32) {
		t.Helper()
		A.heal(t)
		if n := loads.Load(); n != want {
			t.Fatalf("%s: %d storage reads, want %d", when, n, want)
		}
	}
	expect("first parked tick", 1)
	expect("same instant", 1)
	expect("same instant again", 1)
	for _, retry := range []time.Duration{
		30 * time.Second, time.Minute, 2 * time.Minute, 4 * time.Minute, 8 * time.Minute,
		15 * time.Minute, 15 * time.Minute,
	} {
		before := loads.Load()
		advance(retry - time.Second)
		expect("a second before the retry "+retry.String(), before)
		advance(time.Second)
		expect("at the retry "+retry.String(), before+1)
	}
	if !A.parked() {
		t.Fatal("the copy healed although its missing edit exists nowhere")
	}

	// The tab reconnects in effect and sends what it holds, m included.
	carol.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(carol.doc, nil)))
	waitFor(t, "m to unpark n on A", func() bool { return !A.parked() })
	before := loads.Load()
	expect("after the copy healed", before)
	A.s.heals.mu.Lock()
	_, tracked := A.s.heals.rooms[lifecycleRoom]
	A.s.heals.mu.Unlock()
	if tracked {
		t.Fatal("a healed room keeps its backoff")
	}
}

// lostEdit is two instances where B's relay lost x and nothing builds on it, so
// nothing parks on A.
type lostEdit struct {
	A, B       *lcInstance
	alice, bob *lcTab
	lr         *lossyRelay
}

func loseEdit(t *testing.T) lostEdit {
	t.Helper()
	e := newLCEnv(t)
	var lr *lossyRelay
	A := e.instance("A", testConfig())
	B := e.instanceWith("B", testConfig(), lossy(&lr))
	alice := openLCTab(t, A, "alice", 101)
	bob := openLCTab(t, B, "bob", 202)
	t.Cleanup(func() { runtime.KeepAlive(alice); runtime.KeepAlive(bob) })
	bob.insertText("b1 ")
	waitFor(t, "b1 on A", func() bool { return strings.Contains(A.text(), "b1 ") })

	lr.dropOut.Store(1)
	lr.keepLost.Store(true)
	bob.insertText("x")
	waitFor(t, "B's relay to drop x", func() bool { return lr.dropOut.Load() == 0 })
	if within(300*time.Millisecond, func() bool { return strings.Contains(A.text(), "x") }) {
		t.Fatal("A got x although B's relay dropped it; the test exercises nothing")
	}
	return lostEdit{A: A, B: B, alice: alice, bob: bob, lr: lr}
}

// converged checks that A's copy and alice's tab reach want.
func (l lostEdit) converged(t *testing.T, want string) {
	t.Helper()
	if !within(3*time.Second, func() bool { return l.A.text() == want }) {
		t.Fatalf("A's copy = %q, want %q", l.A.text(), want)
	}
	if !waitForText(t, l.alice.e2eClient, "content", want) {
		t.Fatalf("alice's tab = %q, want %q", l.alice.doc.GetText("content").ToString(), want)
	}
}

// TestHeal_RepublishesARoomTheRelayLostAnUpdateFor: one tick on B republishes
// the update its relay lost, and A and alice's tab get x.
func TestHeal_RepublishesARoomTheRelayLostAnUpdateFor(t *testing.T) {
	t.Parallel()
	l := loseEdit(t)
	l.B.heal(t)
	l.converged(t, l.B.text())
}

// lostZ is an update B's loaded copy lacks, as one lost by the copy B replaced
// when B reloaded before it was stored.
func lostZ(t *testing.T, B *lcInstance) []byte {
	t.Helper()
	other := crdt.New()
	txt := other.GetText("content")
	other.Transact(func(txn *crdt.Transaction) { txt.Insert(txn, 0, "z", nil) })
	if strings.Contains(B.text(), "z") {
		t.Fatal("B's copy has z; the test exercises nothing")
	}
	return crdt.EncodeStateAsUpdateV1(other, nil)
}

// everyoneHasZ checks that both copies and both tabs reach z.
func (l lostEdit) everyoneHasZ(t *testing.T) {
	t.Helper()
	if !within(3*time.Second, func() bool { return strings.Contains(l.A.text(), "z") }) {
		t.Fatalf("A's copy = %q, want the lost z", l.A.text())
	}
	if !strings.Contains(l.B.text(), "z") {
		t.Fatalf("B's copy = %q, want the lost z; B's relay does not hand B its own republish", l.B.text())
	}
	want := l.B.text()
	l.converged(t, want)
	if !waitForText(t, l.bob.e2eClient, "content", want) {
		t.Fatalf("bob's tab = %q, want %q", l.bob.doc.GetText("content").ToString(), want)
	}
}

// TestHeal_RepublishesALostUpdateTheLoadedCopyLacks: a room reloaded before its
// lost update was stored loads without it, so republishing the loaded copy would
// send everything but that update. The lost update itself is sent, and applied
// to B's copy too, since B's relay does not hand B its own entries back.
func TestHeal_RepublishesALostUpdateTheLoadedCopyLacks(t *testing.T) {
	t.Parallel()
	l := loseEdit(t)
	l.B.heal(t) // x reaches A
	l.converged(t, l.B.text())

	l.lr.lose(lostZ(t, l.B))
	l.B.heal(t)
	l.everyoneHasZ(t)
}

// TestHeal_RepublishesTheStateWhenTooManyWereLost: past the relay's cap the lost
// updates are not kept, so B sends its loaded copy and stored state instead.
func TestHeal_RepublishesTheStateWhenTooManyWereLost(t *testing.T) {
	t.Parallel()
	l := loseEdit(t)
	l.lr.lose(make([]byte, relaypolicy.LostCap+1))
	l.B.heal(t)
	l.converged(t, l.B.text())
}

// TestHeal_AppliesTheStoredStateWhenTooManyWereLost: past the cap, an update
// only storage holds (the replaced copy stored it after B reloaded) reaches B's
// copy and bob's tab as well as A.
func TestHeal_AppliesTheStoredStateWhenTooManyWereLost(t *testing.T) {
	t.Parallel()
	l := loseEdit(t)
	z := lostZ(t, l.B)
	inner := l.B.s.stored
	l.B.s.stored = func(ctx context.Context, room string) ([]byte, error) {
		state, err := inner(ctx, room)
		if err != nil || len(state) == 0 {
			return z, err
		}
		return crdt.MergeUpdatesV1(state, z)
	}
	l.lr.lose(make([]byte, relaypolicy.LostCap+1))
	l.B.heal(t)
	l.everyoneHasZ(t)
}

// TestHealer_AReloadDoesNotWaitOutTheOldCopysBackoff: ygo gives every load a new
// doc, so a room reloaded between two ticks is healed at once rather than after
// the backoff its previous copy had reached.
func TestHealer_AReloadDoesNotWaitOutTheOldCopysBackoff(t *testing.T) {
	t.Parallel()
	h := newHealer()
	at := time.Date(2026, 11, 30, 0, 0, 0, 0, time.UTC)
	h.now = func() time.Time { return at }
	const room = "reloaded"
	old := crdt.New()
	for range 6 { // the backoff reaches healMaxRetry
		if !h.start(room, old, true) {
			t.Fatal("a due heal did not start")
		}
		h.finish(room, true)
		at = at.Add(healMaxRetry)
	}
	at = at.Add(-healMaxRetry + time.Second)
	if h.start(room, old, true) {
		t.Fatal("the same copy skipped its backoff")
	}

	reloaded := crdt.New()
	if !h.start(room, reloaded, true) {
		t.Fatal("a reloaded room waited out the backoff of the copy it replaced")
	}
	h.finish(room, true)
	at = at.Add(healFirstRetry)
	if !h.start(room, reloaded, true) {
		t.Fatal("the reloaded room's second heal did not start after the first retry")
	}
}

// TestHealer_AReloadWaitsForTheOldCopysHealInFlight: a heal still running on the
// replaced copy is not joined by a second; the next tick starts it.
func TestHealer_AReloadWaitsForTheOldCopysHealInFlight(t *testing.T) {
	t.Parallel()
	h := newHealer()
	const room = "reloaded"
	old, reloaded := crdt.New(), crdt.New()
	if !h.start(room, old, true) {
		t.Fatal("a first heal did not start")
	}
	if h.start(room, reloaded, true) {
		t.Fatal("a second heal ran beside one in flight")
	}
	h.finish(room, true)
	if !h.start(room, reloaded, true) {
		t.Fatal("the reloaded room was held by the replaced copy's backoff")
	}
}
