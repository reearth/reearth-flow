// Package pg implements ygo's cluster.Relay over Postgres unlogged tables, as a
// drop-in alternative to internal/redis.
//
// Deliberately a mirror of internal/redis/relay.go — same roomState, same bounded
// write queue, same three per-room goroutines — so the two diff cleanly and the
// four bugs already fixed there stay fixed here. Each is marked below.
//
// NOT wire-compatible with the Rust server: a Postgres-backed Go instance and a
// Redis-backed Rust instance serving the same document cannot see each other and
// will silently fork it. Only enable where no Rust instance is live.
package pg

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"sync"
	"sync/atomic"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/reearth/ygo/cluster"

	"github.com/reearth/reearth-flow/websocket-go/internal/latency"
	"github.com/reearth/reearth-flow/websocket-go/internal/relaypolicy"
)

// ErrRelayClosed is returned by Publish after Close.
var ErrRelayClosed = errors.New("pg: relay closed")

// Read bounds. readLimit matches the Redis reader's XREAD COUNT so one iteration
// holds a comparable number of entries in memory.
const readLimit = 512

// Write-queue bounds, identical to the Redis relay: Publish enqueues onto a
// bounded per-room channel and returns immediately, and a per-room writer drains
// it in batches. On overflow the enqueue drops and counts, which a later flush plus
// a reconnect catch-up recovers.
const (
	writeQueueCap  = 1024
	syncBatch      = 100
	awarenessBatch = 50

	// writeTimeout bounds one batched insert attempt, and lateWriteTimeout one
	// late write, matching the Redis relay.
	writeTimeout     = 2 * time.Second
	lateWriteTimeout = 2 * time.Second
)

// minNotifyConns is the smallest pool the notify fan-out can run on. The listener
// checks out one connection for the life of the process, so a pool of 1 leaves
// nothing for reads, writes, heartbeats or the election: every query blocks forever
// and the service serves a healthy /health while documents stop syncing.
const minNotifyConns = 2

// forceEvictAttempts bounds ForceEvict's re-check loop. Each pass evicts whatever
// roomState is current; a successor installed mid-pass costs one more. More than a
// handful means the document is reconnecting faster than it can be torn down, which
// is a caller problem, not something to spin on.
const forceEvictAttempts = 8

// evictTimeout bounds the last-instance durability I/O (heartbeat removal, active
// re-check, GCS flush, row delete).
const evictTimeout = 30 * time.Second

// activeTimeout is how long since a heartbeat an instance still counts as live. It
// mirrors the Redis relay's activeTimeoutSecs and is deliberately shorter than the
// janitor's reap window, so liveness is decided by seen_at and never by whether a
// row has been reaped yet.
const activeTimeout = 60 * time.Second

// heartbeatRefresh is how often each room re-stamps seen_at.
const heartbeatRefresh = 30 * time.Second

// Flusher is the relay's last-instance persistence seam. Mirrors redis.Flusher.
type Flusher interface {
	// FlushRoom persists the room's converged document to GCS.
	//
	// CONTRACT: FlushRoom MUST hold the room's read lock for its entire critical
	// section (it fences the row DELETE the relay runs immediately after) and MUST
	// NOT delete the rows itself. On error the relay skips the delete so the
	// un-persisted rows survive for a reconnect to replay.
	FlushRoom(ctx context.Context, room string) error
}

// LastInstanceFlusher is a Flusher with more to do when the last instance lets
// a room go than when the relay only needs a durable checkpoint of a live room:
// the relay calls FlushLastInstance instead of FlushRoom on that path. The same
// CONTRACT applies.
type LastInstanceFlusher interface {
	Flusher
	FlushLastInstance(ctx context.Context, room string) error
}

// flushLastInstance persists a room the last instance is letting go.
func flushLastInstance(ctx context.Context, f Flusher, room string) error {
	if lf, ok := f.(LastInstanceFlusher); ok {
		return lf.FlushLastInstance(ctx, room)
	}
	return f.FlushRoom(ctx, room)
}

type noopFlusher struct{}

func (noopFlusher) FlushRoom(context.Context, string) error { return nil }

// Options configures a Relay.
type Options struct {
	// Q is the database handle, normally a *pgxpool.Pool.
	Q Querier
	// Logger MUST NEVER receive row payloads or secrets — only room id and error
	// class. Defaults to slog.Default().
	Logger *slog.Logger
	// Flusher is the GCS persistence seam; defaults to a no-op.
	Flusher Flusher
	// PollEvery is the reader's poll period. Zero disables polling entirely, which
	// is what the notify-only fan-out wants.
	PollEvery time.Duration
	// Notify holds a LISTEN connection and wakes readers on commit. Requires Q to
	// be a *pgxpool.Pool (it needs a dedicated connection); New rejects the
	// combination otherwise rather than silently never delivering.
	Notify bool
	// ReadLag makes the reader ignore rows younger than this. Zero (the default)
	// is correct: serializeInsertSQL already guarantees a document's ids commit in
	// allocation order, so there is no timing window to cover. It exists only as an
	// escape hatch for rows that could reach ws_stream without taking the insert
	// lock, and any non-zero value is added directly to delivery latency.
	ReadLag time.Duration
}

// Relay implements cluster.Relay over ws_stream / ws_instance.
type Relay struct {
	q        Querier
	clientID int64
	log      *slog.Logger
	flusher  Flusher
	poll     time.Duration
	readLag  time.Duration
	pool     *pgxpool.Pool // non-nil only when notify is enabled
	latency  *latency.Recorder

	// droppedWrites counts outbound updates that did not reach the stream.
	droppedWrites atomic.Uint64
	// lateWrites counts updates written after their room stopped being active
	// here; see publishLate.
	lateWrites atomic.Uint64

	// bgWG tracks the relay-scoped goroutines (LISTEN, latency reporting) and
	// bgCancel stops them. Close must be able to stop them ITSELF: waiting on
	// goroutines that only exit with the Start context deadlocks any caller that
	// closes before cancelling, which the cluster.Relay contract permits.
	bgWG     sync.WaitGroup
	bgCancel context.CancelFunc

	// beforeRestore, when set, runs in restoreSuccessor between finding the
	// successor and writing its heartbeat (test injection only).
	beforeRestore func()
	// beforePass, when set, runs at the start of each reader pass (test
	// injection only).
	beforePass atomic.Pointer[func()]

	// presenceMu makes a restore for a successor and that successor's own removal
	// of the heartbeat happen one after the other. It is taken before mu, never after.
	presenceMu sync.Mutex

	mu     sync.Mutex
	sink   cluster.Sink
	ctx    context.Context
	rooms  map[string]*roomState
	closed bool
}

type roomState struct {
	cancel context.CancelFunc
	wg     sync.WaitGroup

	// activations counts the ygo rooms using this state. ygo can activate a new
	// room under the same name before deactivating the old one.
	activations int
	// replay asks the reader to read the room's rows from the start: a room
	// activated onto this state loaded from storage, which can lack rows the
	// reader already applied to the room it replaces.
	replay bool
	// replayed is closed once a replay finishes with none asked for since it
	// began; nil when no replay is pending.
	replayed chan struct{}

	// writeCh is the bounded outbound queue; Publish enqueues non-blockingly.
	writeCh chan writeItem

	// evicting refuses Publish so no INSERT races the DELETE.
	evicting bool

	// cursor is the per-reader position, advanced past self-filtered rows too.
	cursor int64

	// lost holds the sync updates for this room that failed to reach the table,
	// which other instances lack until the room is republished. gapWarned keeps
	// the warning to one per room.
	lost      relaypolicy.Lost
	gapWarned bool

	// wake nudges the reader out of its wait when a notification arrives. Capacity
	// 1 and sent non-blockingly, so wakeups coalesce rather than queue.
	wake chan struct{}

	// caughtUp is closed once the reader has replayed the rows the room had
	// when it was activated; done when the reader stops.
	caughtUp chan struct{}
	done     chan struct{}
}

type writeItem struct {
	kind cluster.Kind
	data []byte
}

var _ cluster.Relay = (*Relay)(nil)

// New builds a Relay and draws the per-process client id. It does NOT apply the
// schema — call Migrate first.
func New(opts Options) (*Relay, error) {
	if opts.Q == nil {
		return nil, errors.New("pg: nil Querier")
	}
	id, err := newInstanceID()
	if err != nil {
		return nil, err
	}
	log := opts.Logger
	if log == nil {
		log = slog.Default()
	}
	fl := opts.Flusher
	if fl == nil {
		fl = noopFlusher{}
	}
	// A relay with neither a poll interval nor notify would activate rooms and
	// never read them: documents would look healthy and silently stop syncing.
	if opts.PollEvery <= 0 && !opts.Notify {
		return nil, errors.New("pg: relay needs PollEvery, Notify, or both")
	}

	var pool *pgxpool.Pool
	if opts.Notify {
		p, ok := opts.Q.(*pgxpool.Pool)
		if !ok {
			return nil, errors.New("pg: Notify requires Q to be a *pgxpool.Pool (LISTEN needs a dedicated connection)")
		}
		// Refuse a pool the listener would monopolise. Starting anyway produces a
		// service that passes its health check and never syncs a document, which is
		// far worse to diagnose than a startup error.
		if max := p.Config().MaxConns; max < minNotifyConns {
			return nil, fmt.Errorf("pg: %s fan-out needs pool_max_conns >= %d, got %d: the LISTEN connection is held for the process lifetime and would leave none for queries",
				"notify", minNotifyConns, max)
		}
		pool = p
	}

	return &Relay{
		q:        opts.Q,
		clientID: id,
		log:      log,
		flusher:  fl,
		poll:     opts.PollEvery,
		readLag:  opts.ReadLag,
		pool:     pool,
		latency:  latency.New(log, backendLabel(opts)),
		rooms:    make(map[string]*roomState),
	}, nil
}

// backendLabel names the arm in the latency log. The fan-out is part of the name
// because poll and notify are the two things being compared: a report that said
// only "postgres" could not be attributed to either.
func backendLabel(opts Options) string {
	switch {
	case opts.Notify && opts.PollEvery > 0:
		return "postgres/hybrid"
	case opts.Notify:
		return "postgres/notify"
	default:
		return "postgres/poll"
	}
}

// lockKeyFor is the read-lock key for a room. It must match the key the flusher
// passes to Locker.TryWithLock, or the election would fence against nothing.
func lockKeyFor(room string) string { return "read:lock:" + room }

// Start binds the Sink and records the delivery context. Per-room delivery begins
// at RoomActivated. Cancelling ctx (or calling Close) stops the relay.
func (r *Relay) Start(ctx context.Context, sink cluster.Sink) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.closed {
		return ErrRelayClosed
	}
	r.sink = sink
	r.ctx = ctx

	// Derived so either cancelling ctx or calling Close stops these.
	bgCtx, cancel := context.WithCancel(ctx)
	r.bgCancel = cancel

	// One listener per relay, started here rather than per room: LISTEN is
	// connection-scoped but the channel is shared, so rooms multiplex over it.
	if r.pool != nil {
		r.bgWG.Go(func() { newListener(r.pool, r.log, r.wakeRoom).run(bgCtx) })
	}
	r.bgWG.Go(func() { r.latency.Run(bgCtx) })
	return nil
}

// Publish enqueues one update onto the room's bounded write queue and returns
// immediately. It must NOT insert inline: that would block the publishing
// goroutine on database latency. Silent no-op while the room is evicting; a full
// queue drops and counts. Returns ErrRelayClosed after Close.
func (r *Relay) Publish(_ context.Context, out cluster.Outbound) error {
	r.mu.Lock()
	if r.closed {
		r.mu.Unlock()
		return ErrRelayClosed
	}
	rs, ok := r.rooms[out.Room]
	if !ok || rs.evicting {
		r.mu.Unlock()
		r.publishLate(out)
		return nil
	}
	// Enqueue while holding r.mu: RoomDeactivated sets evicting under it before
	// stopping the writer, so the writer's final drain always sees this item.
	// Copy the payload: the caller's slice may alias internal buffers.
	item := writeItem{kind: out.Kind, data: append([]byte(nil), out.Data...)}
	select {
	case rs.writeCh <- item:
		r.mu.Unlock()
	default:
		// Blocking here would stall ygo's lane worker, so the update is dropped and
		// kept for the room's republish.
		r.markGapLocked(out.Room, rs, []writeItem{item}, "write queue full", nil)
		r.mu.Unlock()
		r.droppedWrites.Add(1)
	}
	return nil
}

// publishLate writes a document update that ygo hands over after deactivating
// its room here, which other instances holding the room still need. With no other
// holder the update is already persisted and nobody needs it, which is what the
// Redis relay's NOMKSTREAM decides for its stream.
func (r *Relay) publishLate(out cluster.Outbound) {
	if out.Kind != cluster.KindSync {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), lateWriteTimeout)
	defer cancel()
	var others int
	if err := r.q.QueryRow(ctx, otherInstancesSQL, out.Room, r.clientID, secs(activeTimeout)).Scan(&others); err != nil {
		r.droppedWrites.Add(1)
		r.log.Warn("relay could not check for other holders of a late update; they miss it until they reload the room",
			"room", out.Room, "err", err)
		return
	}
	if others == 0 {
		return
	}
	item := writeItem{kind: out.Kind, data: append([]byte(nil), out.Data...)}
	if err := r.append(ctx, out.Room, []writeItem{item}); err != nil {
		r.droppedWrites.Add(1)
		r.log.Warn("relay could not write a late update; instances holding the room miss it until they reload it",
			"room", out.Room, "err", err)
		return
	}
	r.lateWrites.Add(1)
}

// LateWrites returns the cumulative count of updates written after their room
// stopped being active here.
func (r *Relay) LateWrites() uint64 { return r.lateWrites.Load() }

// markGap records updates for the room that did not reach the table, keeping
// them for its republish. It warns once per room; droppedWrites counts every loss.
func (r *Relay) markGap(room string, rs *roomState, lost []writeItem, reason string, err error) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.markGapLocked(room, rs, lost, reason, err)
}

func (r *Relay) markGapLocked(room string, rs *roomState, lost []writeItem, reason string, err error) {
	// An evicting state's writer drains after a reload replaced it; the loss goes
	// to the replacement, which is the state a republish reads.
	keep := rs
	if next, ok := r.rooms[room]; ok && next != rs {
		keep = next
	}
	for _, it := range lost {
		keep.lost.Add(it.kind, it.data)
	}
	if rs.gapWarned {
		return
	}
	rs.gapWarned = true
	args := []any{"room", room, "reason", reason}
	if err != nil {
		args = append(args, "err", err)
	}
	r.log.Warn("relay lost an update; instances holding the room miss it until the room is republished", args...)
}

// OutboundGap reports whether an update for a room this instance holds failed to
// reach the other instances holding it.
func (r *Relay) OutboundGap(room string) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	rs, ok := r.rooms[room]
	return ok && rs.lost.Any()
}

// TakeOutboundGap returns the sync updates for the room that failed to reach the
// other instances since the last call, and clears them. A republish that is
// lost in turn is kept again.
func (r *Relay) TakeOutboundGap(room string) (relaypolicy.Lost, bool) {
	r.mu.Lock()
	defer r.mu.Unlock()
	rs, ok := r.rooms[room]
	if !ok || rs.evicting || !rs.lost.Any() {
		return relaypolicy.Lost{}, false
	}
	rs.gapWarned = false
	return rs.lost.Take(), true
}

// DroppedWrites returns the cumulative count of updates dropped on a full queue
// or for a room no longer active here.
func (r *Relay) DroppedWrites() uint64 { return r.droppedWrites.Load() }

// ErrRoomNotActive is what WaitCaughtUp returns for a room this instance does
// not hold, or stops holding while waiting.
var ErrRoomNotActive = errors.New("pg: room not active on this instance")

// caughtUpPoll is how often WaitCaughtUp checks the reader's cursor.
const caughtUpPoll = 5 * time.Millisecond

// caughtUpRewake is how often WaitCaughtUp wakes the reader while it waits.
const caughtUpRewake = 100 * time.Millisecond

// WaitCaughtUp waits until this instance's reader has applied every row the
// room had when it was called, so the room's document holds every update
// other instances had written by then.
func (r *Relay) WaitCaughtUp(ctx context.Context, room string) error {
	r.mu.Lock()
	rs, ok := r.rooms[room]
	active := ok && !rs.evicting
	var replayed chan struct{}
	if active {
		replayed = rs.replayed
	}
	r.mu.Unlock()
	if !active {
		return ErrRoomNotActive
	}
	var target int64
	if err := r.q.QueryRow(ctx, headSQL, room).Scan(&target); err != nil {
		return err
	}
	for _, ch := range []chan struct{}{rs.caughtUp, replayed} {
		if ch == nil {
			continue
		}
		select {
		case <-ch:
		case <-rs.done:
			return ErrRoomNotActive
		case <-ctx.Done():
			return ctx.Err()
		}
	}
	// Read now rather than at the next poll, and again while the target is
	// outstanding: with ReadLag a row can still be too young when the commit
	// notice wakes the reader, and a notify-only reader gets no other wake.
	r.wakeRoom(room)
	woke := time.Now()
	for {
		r.mu.Lock()
		cur := rs.cursor
		r.mu.Unlock()
		if cur >= target {
			return nil
		}
		if time.Since(woke) >= caughtUpRewake {
			r.wakeRoom(room)
			woke = time.Now()
		}
		select {
		case <-rs.done:
			return ErrRoomNotActive
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(caughtUpPoll):
		}
	}
}

// ActiveInstances counts the instances holding room, by their heartbeats.
func (r *Relay) ActiveInstances(ctx context.Context, room string) (int, error) {
	return r.activeInstances(ctx, room)
}

// RoomActivated starts the room's reader, heartbeat and writer, and registers this
// instance as live. Every call is matched by one RoomDeactivated, and the room
// stays active until the last of them: ygo can activate a room again before
// deactivating the room it replaces.
//
// Catch-up replay is performed by the reader goroutine, NOT inline here: ygo invokes
// RoomActivated while holding its rooms lock, so injecting during the callback
// re-enters the Server (Sink.Inject -> getOrCreateRoom) and deadlocks on that
// non-reentrant lock (ygo#133). The heartbeat is registered before the reader starts
// so a concurrent evictor sees this node active.
func (r *Relay) RoomActivated(room string) {
	r.mu.Lock()
	if r.closed || r.sink == nil {
		r.mu.Unlock()
		return
	}
	old, ok := r.rooms[room]
	if ok && !old.evicting {
		old.activations++
		old.replay = true
		if old.replayed == nil {
			old.replayed = make(chan struct{})
		}
		r.mu.Unlock()
		select {
		case old.wake <- struct{}{}:
		default:
		}
		return
	}
	// An evicting state is replaced at once rather than waited for: its eviction
	// may be waiting on the reader goroutine this call is running on.
	ctx, cancel := context.WithCancel(r.ctx)
	rs := &roomState{
		activations: 1,
		cancel:      cancel,
		writeCh:     make(chan writeItem, writeQueueCap),
		wake:        make(chan struct{}, 1),
		caughtUp:    make(chan struct{}),
		done:        make(chan struct{}),
	}
	if ok {
		// It replaces a room whose state is still evicting, and that room's losses
		// are still owed a republish.
		rs.lost.Absorb(&old.lost)
	}
	r.rooms[room] = rs
	sink := r.sink
	r.mu.Unlock()

	if err := r.heartbeat(ctx, room); err != nil {
		r.log.Debug("relay heartbeat init failed", "room", room, "err", err)
	}

	rs.wg.Add(3)
	go r.readLoop(ctx, room, rs, sink)
	go r.heartbeatLoop(ctx, room, rs)
	go r.writeLoop(ctx, room, rs)
}

// RoomDeactivated ends one RoomActivated. On the last, it stops the room's
// goroutines and runs the locked evict path: if this is the last active instance,
// flush to GCS then safe-delete the rows.
func (r *Relay) RoomDeactivated(room string) {
	r.mu.Lock()
	rs, ok := r.rooms[room]
	if !ok || r.closed || rs.evicting {
		r.mu.Unlock()
		return
	}
	rs.activations--
	if rs.activations > 0 {
		r.mu.Unlock()
		return
	}
	// Refuse Publish for the whole critical section so no INSERT races the DELETE.
	rs.evicting = true
	r.mu.Unlock()

	rs.cancel()
	rs.wg.Wait()

	r.evict(room, rs)

	r.mu.Lock()
	// A RoomActivated during the eviction installed a successor under the same
	// key, which must stay.
	if r.rooms[room] == rs {
		delete(r.rooms, room)
	}
	r.mu.Unlock()
}

// replaced reports whether a live state replaced rs while rs was evicting.
func (r *Relay) replaced(room string, rs *roomState) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	next, ok := r.rooms[room]
	return ok && next != rs && !next.evicting
}

// restoreSuccessor re-stamps the heartbeat of a state that replaced rs, which
// rs's eviction removed because both share this instance's id. Holding presenceMu
// throughout means a successor that leaves removes the heartbeat after this.
func (r *Relay) restoreSuccessor(ctx context.Context, room string, rs *roomState) {
	r.presenceMu.Lock()
	defer r.presenceMu.Unlock()
	if !r.replaced(room, rs) {
		return
	}
	if r.beforeRestore != nil {
		r.beforeRestore()
	}
	if err := r.heartbeat(ctx, room); err != nil {
		r.log.Warn("relay could not restore the heartbeat of a reactivated room", "room", room, "err", err)
	}
}

// Close stops every room's goroutines. It does NOT close the Querier: the pool is
// shared with the locker and the health probe, and is owned by the caller.
func (r *Relay) Close() error {
	r.mu.Lock()
	if r.closed {
		r.mu.Unlock()
		return nil
	}
	r.closed = true
	rooms := make([]*roomState, 0, len(r.rooms))
	for _, rs := range r.rooms {
		rs.cancel()
		rooms = append(rooms, rs)
	}
	r.rooms = make(map[string]*roomState)
	bgCancel := r.bgCancel
	r.mu.Unlock()

	for _, rs := range rooms {
		rs.wg.Wait()
	}
	// Stop the relay-scoped goroutines rather than waiting for the caller to cancel
	// the Start context, then wait so the listener's pooled connection is released
	// before the pool is closed. nil when Start was never called.
	if bgCancel != nil {
		bgCancel()
	}
	r.bgWG.Wait()
	return nil
}

// ForceEvict is the rollback entry point: stop the room's goroutines and
// unconditionally delete its rows WITHOUT a GCS flush, under the evicting guard so
// a concurrent Publish or reconnect cannot revive rolled-back state. Idempotent;
// safe even if the room is not resident.
func (r *Relay) ForceEvict(ctx context.Context, room string) error {

	for attempt := 0; attempt < forceEvictAttempts; attempt++ {
		r.mu.Lock()
		if r.closed {
			r.mu.Unlock()
			return ErrRelayClosed
		}
		rs, resident := r.rooms[room]
		if resident {
			rs.evicting = true
		}
		r.mu.Unlock()

		if resident {
			rs.cancel()
			// Deliberately NOT under r.mu: readLoop can be inside sink.Inject, which
			// re-enters ygo, and ygo calls RoomActivated under its own rooms lock.
			rs.wg.Wait()
		}

		r.presenceMu.Lock()
		if _, err := r.q.Exec(ctx, removeHeartbeatSQL, room, r.clientID); err != nil {
			r.log.Debug("relay force-evict heartbeat removal failed", "room", room, "err", err)
		}
		r.presenceMu.Unlock()
		if _, err := r.q.Exec(ctx, forceDeleteSQL, room); err != nil {
			r.log.Debug("relay force-evict delete failed", "room", room, "err", err)
			return err
		}

		r.mu.Lock()
		current, stillResident := r.rooms[room]
		if !stillResident {
			r.mu.Unlock()
			return nil
		}
		if current == rs {
			delete(r.rooms, room)
			r.mu.Unlock()
			return nil
		}
		// A successor was installed while this pass ran; evict it too.
		r.mu.Unlock()
	}
	return fmt.Errorf("pg: force evict %s: room kept reactivating after %d attempts", room, forceEvictAttempts)
}

// evict removes this node's heartbeat; if no instance remains active it flushes to
// GCS then safe-deletes the rows under the election's atomic re-check.
//
// It runs on a fresh bounded context, NOT the relay delivery context: on graceful
// shutdown ygo cancels the delivery context BEFORE closing peers (which triggers
// this eviction), so reusing it would abort the last-instance flush and silently
// lose the room's latest state.
//
// A state that replaced rs during the eviction keeps this instance live: the
// rows are kept, and its heartbeat is restored at the end.
func (r *Relay) evict(room string, rs *roomState) {
	ctx, cancel := context.WithTimeout(context.WithoutCancel(context.Background()), evictTimeout)
	defer cancel()
	defer r.restoreSuccessor(ctx, room, rs)

	r.presenceMu.Lock()
	if _, err := r.q.Exec(ctx, removeHeartbeatSQL, room, r.clientID); err != nil {
		r.log.Debug("relay remove heartbeat failed", "room", room, "err", err)
	}
	r.presenceMu.Unlock()

	active, err := r.activeInstances(ctx, room)
	if err != nil {
		r.log.Debug("relay active-count failed", "room", room, "err", err)
		return
	}
	if active > 0 || r.replaced(room, rs) {
		return
	}

	// Last instance: flush to GCS first, then safe-delete.
	if err := flushLastInstance(ctx, r.flusher, room); err != nil {
		r.log.Debug("relay GCS flush failed", "room", room, "err", err)
		// Do NOT delete the rows on flush failure — un-persisted updates would be
		// lost; a reconnect re-replays them.
		return
	}
	if r.replaced(room, rs) {
		return
	}

	// The lock and the DELETE go in one batch so they share an implicit transaction
	// and execute in this order — see electionLockSQL for why the lock cannot be a
	// CTE alongside the DELETE.
	b := &pgx.Batch{}
	b.Queue(electionLockSQL, room)
	b.Queue(safeDeleteSQL, room, lockKeyFor(room), secs(activeTimeout))
	br := r.q.SendBatch(ctx, b)
	if _, err := br.Exec(); err != nil {
		_ = br.Close()
		r.log.Debug("relay election lock failed", "room", room, "err", err)
		return
	}
	var deleted int64
	if err := br.QueryRow().Scan(&deleted); err != nil {
		_ = br.Close()
		r.log.Debug("relay safe-delete failed", "room", room, "err", err)
		return
	}
	if err := br.Close(); err != nil {
		r.log.Debug("relay safe-delete close failed", "room", room, "err", err)
		return
	}
	if deleted == 0 {
		// The election declined: a peer re-activated, or a flush holds the read
		// lock. Reporting this as an eviction would make the logs claim the document
		// was cleaned up when its rows are still there.
		r.log.Debug("relay eviction declined, room still live", "room", room)
		return
	}
	r.log.Debug("relay evicted room", "room", room, "rows", deleted)
}

// activeInstances counts instances whose heartbeat is within activeTimeout.
func (r *Relay) activeInstances(ctx context.Context, room string) (int, error) {
	var n int
	if err := r.q.QueryRow(ctx, activeInstancesSQL, room, secs(activeTimeout)).Scan(&n); err != nil {
		return 0, err
	}
	return n, nil
}

// heartbeat stamps this instance live for a room.
func (r *Relay) heartbeat(ctx context.Context, room string) error {
	_, err := r.q.Exec(ctx, heartbeatSQL, room, r.clientID)
	return err
}

// heartbeatLoop re-stamps this node's liveness every heartbeatRefresh.
func (r *Relay) heartbeatLoop(ctx context.Context, room string, rs *roomState) {
	defer rs.wg.Done()
	t := time.NewTicker(heartbeatRefresh)
	defer t.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-t.C:
			if err := r.heartbeat(ctx, room); err != nil {
				r.log.Debug("relay heartbeat refresh failed", "room", room, "err", err)
			}
		}
	}
}

// readLoop replays the room's history, then waits for a reason to read again —
// a poll tick, a LISTEN notification, or both, per the configured fan-out.
//
// Catch-up runs here rather than in RoomActivated because ygo holds its rooms lock
// across that callback and an inject would re-enter the Server (ygo#133). Running it
// here preserves catch-up-before-live ordering and the cursor while keeping the
// activation callback re-entrancy-free.
func (r *Relay) readLoop(ctx context.Context, room string, rs *roomState, sink cluster.Sink) {
	defer rs.wg.Done()
	defer close(rs.done)

	// A nil channel blocks forever in a select, which is exactly the behaviour the
	// notify-only fan-out wants: no ticker at all, wake only on notification.
	var tick <-chan time.Time
	if r.poll > 0 {
		t := time.NewTicker(r.poll)
		defer t.Stop()
		tick = t.C
	}

	// The first pass is catch-up: it replays the room's history, which must not be
	// measured as delivery latency.
	live := false
	for {
		if ctx.Err() != nil {
			return
		}
		if hook := r.beforePass.Load(); hook != nil {
			(*hook)()
		}
		r.mu.Lock()
		replay := rs.replay
		if replay {
			rs.replay = false
			rs.cursor = 0
		}
		r.mu.Unlock()
		if err := r.drain(ctx, room, rs, sink, live && !replay); err != nil {
			if errors.Is(err, errStopReading) {
				return
			}
			if replay {
				r.mu.Lock()
				rs.replay = true
				r.mu.Unlock()
			}
			if ctx.Err() != nil {
				return
			}
			r.log.Debug("relay read failed", "room", room, "err", err)
			// Back off to avoid a hot error loop against a sick database.
			select {
			case <-ctx.Done():
				return
			case <-time.After(200 * time.Millisecond):
			}
			continue
		}
		if replay {
			r.mu.Lock()
			if !rs.replay && rs.replayed != nil {
				close(rs.replayed)
				rs.replayed = nil
			}
			r.mu.Unlock()
		}
		if !live {
			close(rs.caughtUp)
		}
		live = true
		select {
		case <-ctx.Done():
			return
		case <-tick:
		case <-rs.wake:
		}
	}
}

// wakeRoom signals one room's reader, or every resident room when room is empty
// (used after a listener reconnect, where missed notifications are unrecoverable
// except by re-reading).
//
// The wake channel has capacity 1 and the send is non-blocking: a pending wakeup
// already means "read again", so coalescing several into one is correct and keeps
// this safe to call from the single listener goroutine.
func (r *Relay) wakeRoom(room string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	if room != "" {
		if rs, ok := r.rooms[room]; ok {
			select {
			case rs.wake <- struct{}{}:
			default:
			}
		}
		return
	}
	for _, rs := range r.rooms {
		select {
		case rs.wake <- struct{}{}:
		default:
		}
	}
}

// errInjectRetry reports a row the room could not take yet; the reader keeps its
// cursor before it and reads it again. errStopReading stops the reader.
var (
	errInjectRetry = errors.New("pg: a row could not be injected yet")
	errStopReading = errors.New("pg: the server is shutting down")
)

// drain reads and injects every eligible row after the cursor, in batches, until it
// catches up. Returns on the first error so readLoop can back off.
func (r *Relay) drain(ctx context.Context, room string, rs *roomState, sink cluster.Sink, measure bool) error {
	for {
		r.mu.Lock()
		from := rs.cursor
		r.mu.Unlock()

		rows, err := r.read(ctx, room, from)
		if err != nil {
			return err
		}
		if len(rows) == 0 {
			return nil
		}

		last := from
		var held error
		for _, e := range rows {
			// Advance past self-originated and unknown-kind rows too, or a burst of
			// our own writes would stall the cursor and we would re-read forever.
			if e.isSelf || !e.known || len(e.data) == 0 {
				last = e.id
				continue
			}
			in := cluster.Inbound{Room: room, Kind: e.kind, Data: e.data}
			err := sink.Inject(ctx, in)
			outcome := relaypolicy.ClassifyInject(ctx, in, err)
			if outcome == relaypolicy.Stop {
				held = errStopReading
				break
			}
			if outcome == relaypolicy.Retry {
				// Keep the cursor before the row and read it again after a backoff.
				r.log.Debug("relay inject failed; reading the row again", "room", room, "kind", e.kind.String(), "err", err)
				held = errInjectRetry
				break
			}
			if outcome == relaypolicy.Skip {
				r.log.Warn("relay skipped a row the room cannot apply", "room", room, "kind", e.kind.String(), "err", err)
			} else if measure {
				// Measure only live deliveries. Catch-up replays rows that may be hours
				// old, and their age is replay depth, not the latency a remote editor saw.
				r.latency.Observe(e.age)
			}
			last = e.id
		}

		r.mu.Lock()
		// Never move the cursor backwards: a concurrent re-activation may have
		// installed a fresh roomState, and this goroutine's batch is then stale.
		if last > rs.cursor {
			rs.cursor = last
		}
		r.mu.Unlock()
		if held != nil {
			return held
		}

		// A short batch means we have caught up; wait for the next tick.
		if len(rows) < readLimit {
			return nil
		}
	}
}

// read fetches one batch of eligible rows after the cursor.
func (r *Relay) read(ctx context.Context, room string, after int64) ([]entry, error) {
	rows, err := r.q.Query(ctx, readSQL, room, after, secs(r.readLag), readLimit)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := make([]entry, 0, 16)
	for rows.Next() {
		var (
			id       int64
			rawKind  int16
			data     []byte
			clientID int64
			ageSecs  float64
		)
		if err := rows.Scan(&id, &rawKind, &data, &clientID, &ageSecs); err != nil {
			return nil, err
		}
		kind, known := decodeKind(rawKind)
		out = append(out, entry{
			id:     id,
			kind:   kind,
			data:   data,
			known:  known,
			isSelf: clientID == r.clientID,
			age:    time.Duration(ageSecs * float64(time.Second)),
		})
	}
	return out, rows.Err()
}

// writeLoop drains the room's bounded queue and inserts each batch in one round
// trip. On ctx cancellation it best-effort drains whatever is buffered, then
// returns.
func (r *Relay) writeLoop(ctx context.Context, room string, rs *roomState) {
	defer rs.wg.Done()
	drain := relaypolicy.NewDrain(ctx)
	defer drain.Close()
	for {
		select {
		case <-ctx.Done():
			r.drainRemaining(drain, room, rs)
			return
		case first := <-rs.writeCh:
			batch := r.collectBatch(room, rs, first)
			r.writeWithRetry(drain, room, rs, batch)
		}
	}
}

// writeWithRetry inserts a batch, retrying a failure before the writer takes
// anything else off the queue so this instance's order holds; once every attempt
// fails, or the drain's deadline passes, the batch is dropped and the room
// flagged. See relaypolicy.Drain for why it writes after the room deactivates.
func (r *Relay) writeWithRetry(drain *relaypolicy.Drain, room string, rs *roomState, batch []writeItem) {
	err := errDrainTimeUp
	for attempt := 0; drain.Context().Err() == nil; attempt++ {
		wctx, cancel := context.WithTimeout(drain.Context(), writeTimeout)
		err = r.append(wctx, room, batch)
		cancel()
		if err == nil {
			return
		}
		if attempt == len(relaypolicy.WriteRetryDelays) || !drain.Wait(relaypolicy.WriteRetryDelays[attempt]) {
			break
		}
	}
	r.droppedWrites.Add(uint64(len(batch)))
	r.markGap(room, rs, batch, "batched insert failed after retries", err)
}

// errDrainTimeUp is the reason for a batch the shutdown drain had no time left
// to write.
var errDrainTimeUp = errors.New("relay: the shutdown drain ran out of time")

// collectBatch accumulates queued items of the same kind as first, up to that
// kind's cap, stopping at a kind boundary or when the queue drains.
func (r *Relay) collectBatch(room string, rs *roomState, first writeItem) []writeItem {
	limit := batchCap(first.kind)
	batch := make([]writeItem, 0, limit)
	batch = append(batch, first)
	for len(batch) < limit {
		select {
		case it := <-rs.writeCh:
			if it.kind != first.kind {
				out := batch
				r.requeue(room, rs, it)
				return out
			}
			batch = append(batch, it)
		default:
			return batch
		}
	}
	return batch
}

// requeue puts an item back at the tail, non-blocking; a full channel drops+counts.
func (r *Relay) requeue(room string, rs *roomState, it writeItem) {
	select {
	case rs.writeCh <- it:
	default:
		r.droppedWrites.Add(1)
		r.markGap(room, rs, []writeItem{it}, "write queue full", nil)
	}
}

// drainRemaining inserts the items buffered at shutdown, each batch retried like
// any other within the drain's deadline; what it cannot insert flags the room.
func (r *Relay) drainRemaining(drain *relaypolicy.Drain, room string, rs *roomState) {
	n := len(rs.writeCh)
	if n == 0 {
		return
	}

	pending := make([]writeItem, 0, n)
	for i := 0; i < n; i++ {
		select {
		case it := <-rs.writeCh:
			pending = append(pending, it)
		default:
			i = n
		}
	}
	for len(pending) > 0 {
		limit := batchCap(pending[0].kind)
		end := 1
		for end < len(pending) && end < limit && pending[end].kind == pending[0].kind {
			end++
		}
		r.writeWithRetry(drain, room, rs, pending[:end])
		pending = pending[end:]
	}
}

// append inserts every item for a room in one batched round trip — the equivalent
// of the Redis pipeline.
func (r *Relay) append(ctx context.Context, room string, items []writeItem) error {
	if len(items) == 0 {
		return nil
	}
	b := &pgx.Batch{}
	// FIRST: serialize this document's inserts so its ids commit in allocation
	// order. See serializeInsertSQL — the reader's cursor depends on it.
	b.Queue(serializeInsertSQL, room)
	for i := range items {
		b.Queue(appendSQL, room, encodeKind(items[i].kind), items[i].data, r.clientID)
	}
	// LAST: wake listening instances. Delivered at commit, so it can never arrive
	// before the rows it announces.
	b.Queue(notifySQL, notifyChannel, room)

	// Close reports the first error from any queued statement, so the batch does
	// not need to be stepped through result by result.
	return r.q.SendBatch(ctx, b).Close()
}

// batchCap returns the per-flush cap for a kind (100 sync / 50 awareness).
func batchCap(k cluster.Kind) int {
	if k == cluster.KindAwareness {
		return awarenessBatch
	}
	return syncBatch
}
