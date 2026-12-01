package redis

import (
	"context"
	"strconv"
	"sync"
	"time"

	goredis "github.com/redis/go-redis/v9"
)

// ygo loads a room before it calls RoomActivated, so until a catch-up pass that
// began after the load completed, no instance may trim or delete stream entries
// the loaded room may lack. LoadStarting fences each load locally and in the
// Go-only doc:loads:{room} hash (field clientId, value deadline in unix seconds),
// cleared by such a pass, a failed load, or the deadline. While a pass is owed,
// every attempt at one and the room's heartbeat refresh the deadline, so it
// lapses only once nothing on this instance is trying to cover the load.
const (
	// loadFenceTTL is a finished load's fence life without a refresh.
	loadFenceTTL = 2 * time.Minute
	// loadFenceMax caps the fence of a load still reading storage, which nothing
	// refreshes. A finished load's fence that a pass has not covered by then is
	// still refreshed, and warned about once.
	loadFenceMax = 10 * time.Minute
	// loadFenceWriteTimeout bounds the fence write a load waits on: the load's own
	// context lives as long as the server.
	loadFenceWriteTimeout = 2 * time.Second
	// loadFenceRetryEvery paces the background rewrite of a fence whose write
	// failed, so other instances see it soon after Redis is reachable again.
	loadFenceRetryEvery = 200 * time.Millisecond
)

// loadsKey is the per-doc load-fence hash. Go-only, like cursorsKey.
func loadsKey(docID string) string { return "doc:loads:" + docID }

// loadFence is one room's pending loads on this instance.
type loadFence struct {
	// io orders this room's fence writes, so a pass's clear cannot land after a
	// newer load's write and remove it. Never taken under Relay.mu.
	io sync.Mutex
	// last is the newest load's sequence number (Relay.loadSeq); 0 if none yet.
	last    uint64
	pending map[uint64]fenceEntry
	// unadvertised: the last write of this fence to Redis failed, so other
	// instances may not see it; retrying: a goroutine is rewriting it. Under mu.
	unadvertised bool
	retrying     bool
}

type fenceEntry struct {
	started  time.Time
	deadline time.Time
	// loading: the load is still reading storage. Its fence lasts to the cap,
	// however long the load takes, and is re-armed when the load ends.
	loading bool
	// overdue: the fence outlived loadFenceMax waiting for a pass, and said so.
	overdue bool
}

// fenceLocked returns room's fence, creating it. Caller holds r.mu.
func (r *Relay) fenceLocked(room string) *loadFence {
	f, ok := r.fences[room]
	if !ok {
		f = &loadFence{pending: make(map[uint64]fenceEntry)}
		r.fences[room] = f
	}
	return f
}

// lockFence returns room's current fence state with its io lock and r.mu both
// held, creating it when create is set; nil (nothing held) when there is none.
// It re-checks after taking io, since the state can be dropped in between.
func (r *Relay) lockFence(room string, create bool) *loadFence {
	for {
		r.mu.Lock()
		f, ok := r.fences[room]
		if !ok {
			if !create {
				r.mu.Unlock()
				return nil
			}
			f = r.fenceLocked(room)
		}
		r.mu.Unlock()
		if r.beforeFenceIO != nil {
			r.beforeFenceIO()
		}
		f.io.Lock()
		r.mu.Lock()
		if r.fences[room] == f {
			return f
		}
		r.mu.Unlock()
		f.io.Unlock()
	}
}

// pruneLocked drops expired loads and returns the latest remaining deadline,
// zero when none remain. Caller holds r.mu.
func (r *Relay) pruneLocked(room string, f *loadFence) time.Time {
	now := r.now()
	var latest time.Time
	for seq, e := range f.pending {
		if !e.deadline.After(now) {
			delete(f.pending, seq)
			r.log.Warn("relay load fence expired before a pass covered it; trims of the room may resume", "room", room, "loading", e.loading)
			continue
		}
		if e.deadline.After(latest) {
			latest = e.deadline
		}
	}
	return latest
}

// LoadStarting fences a load of room before it reads storage; call the returned
// func with the load's result, and a failed load drops its fence at once. A Redis
// failure never fails or stalls the load past loadFenceWriteTimeout: the fence is
// rewritten in the background until other instances can see it.
func (r *Relay) LoadStarting(ctx context.Context, room string) func(err error) {
	f := r.lockFence(room, true)
	r.loadSeq++
	seq := r.loadSeq
	f.last = seq
	now := r.now()
	f.pending[seq] = fenceEntry{started: now, deadline: now.Add(loadFenceMax), loading: true}
	latest := r.pruneLocked(room, f)
	r.mu.Unlock()
	r.advertise(ctx, room, f, latest)
	f.io.Unlock()

	return func(err error) {
		f.io.Lock()
		defer f.io.Unlock()
		r.mu.Lock()
		if r.fences[room] != f {
			// Dropped as idle: this load's fence had already expired.
			r.mu.Unlock()
			return
		}
		if e, ok := f.pending[seq]; ok {
			if err != nil {
				delete(f.pending, seq)
			} else {
				e.loading = false
				e.deadline = r.now().Add(loadFenceTTL)
				f.pending[seq] = e
			}
		}
		latest := r.pruneLocked(room, f)
		r.mu.Unlock()
		r.advertise(ctx, room, f, latest)
	}
}

// passBegin returns the loads a pass starting now covers: those that have
// finished reading storage. A load still reading can take its snapshot after the
// pass reads the stream, so it waits for a later pass, as does every load that
// starts or finishes after this; sequence numbers cannot express that.
func (r *Relay) passBegin(room string) map[uint64]struct{} {
	r.mu.Lock()
	defer r.mu.Unlock()
	f, ok := r.fences[room]
	if !ok {
		return nil
	}
	var covered map[uint64]struct{}
	for seq, e := range f.pending {
		if e.loading {
			continue
		}
		if covered == nil {
			covered = make(map[uint64]struct{})
		}
		covered[seq] = struct{}{}
	}
	return covered
}

// passRefresh keeps every finished load of room fenced while a pass is owed: a
// load that began after a running pass is waiting for the next one, and a pass
// that keeps failing still owes the room the entries it lacks.
func (r *Relay) passRefresh(ctx context.Context, room string) {
	f := r.lockFence(room, false)
	if f == nil {
		return
	}
	defer f.io.Unlock()
	now := r.now()
	for seq, e := range f.pending {
		if e.loading {
			continue
		}
		e.deadline = now.Add(loadFenceTTL)
		if !e.overdue && now.Sub(e.started) > loadFenceMax {
			e.overdue = true
			r.log.Warn("relay load fence still waiting for a catch-up pass; the room's stream is not trimmed meanwhile", "room", room, "age", now.Sub(e.started))
		}
		f.pending[seq] = e
	}
	latest := r.pruneLocked(room, f)
	r.mu.Unlock()
	if !latest.IsZero() {
		r.advertise(ctx, room, f, latest)
	}
}

// passEnd clears the loads a completed pass covered, as passBegin returned them.
func (r *Relay) passEnd(ctx context.Context, room string, covered map[uint64]struct{}) {
	if len(covered) == 0 {
		return
	}
	f := r.lockFence(room, false)
	if f == nil {
		return
	}
	defer f.io.Unlock()
	for seq := range covered {
		delete(f.pending, seq)
	}
	latest := r.pruneLocked(room, f)
	r.mu.Unlock()
	r.advertise(ctx, room, f, latest)
}

// localFenceLive reports whether a load of room on this instance is still fenced.
func (r *Relay) localFenceLive(room string) bool {
	r.mu.Lock()
	defer r.mu.Unlock()
	f, ok := r.fences[room]
	return ok && !r.pruneLocked(room, f).IsZero()
}

// loadGen is the newest load of room on this instance; it changes whenever a
// load starts, even one that is fenced and cleared again in between two reads.
func (r *Relay) loadGen(room string) uint64 {
	r.mu.Lock()
	defer r.mu.Unlock()
	if f, ok := r.fences[room]; ok {
		return f.last
	}
	return 0
}

// passOwed reports whether rs's reader still owes the room a pass: its first
// catch-up has not finished, or a replay was asked for and has not.
func (r *Relay) passOwed(rs *roomState) bool {
	select {
	case <-rs.caughtUp:
	default:
		return true
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	return rs.replay || rs.replayed != nil
}

// dropFenceIfIdleLocked forgets room's fence state, when nothing is pending, as
// the room's relay state is torn down. A fence still being rewritten stays, so
// its retry can remove the field it left. Caller holds r.mu.
func (r *Relay) dropFenceIfIdleLocked(room string) {
	if f, ok := r.fences[room]; ok && !f.unadvertised && r.pruneLocked(room, f).IsZero() {
		delete(r.fences, room)
	}
}

// advertise writes room's fence (see writeFence). On a failure the fence is
// rewritten in the background until a write lands, since until then another
// instance can trim what the load needs. Caller holds f.io, not r.mu.
func (r *Relay) advertise(ctx context.Context, room string, f *loadFence, latest time.Time) {
	err := r.writeFence(ctx, room, latest)
	r.mu.Lock()
	defer r.mu.Unlock()
	if err == nil {
		f.unadvertised = false
		return
	}
	if !f.unadvertised {
		r.log.Warn("relay could not advertise a load fence; retrying until other instances can see it", "room", room, "err", err)
	}
	f.unadvertised = true
	if !f.retrying && !r.closed {
		// Added under mu while not closed, so Close's bgWG.Wait follows every Add.
		f.retrying = true
		r.bgWG.Go(func() { r.retryAdvertise(room, f) })
	}
}

// retryAdvertise rewrites f, room's current fence, every loadFenceRetryEvery
// until a write lands, the fence is written by other means, or the relay closes.
func (r *Relay) retryAdvertise(room string, f *loadFence) {
	t := time.NewTicker(loadFenceRetryEvery)
	defer t.Stop()
	for attempts := 1; ; attempts++ {
		<-t.C
		f.io.Lock()
		r.mu.Lock()
		if r.closed || !f.unadvertised || r.fences[room] != f {
			f.retrying = false
			r.mu.Unlock()
			f.io.Unlock()
			return
		}
		latest := r.pruneLocked(room, f)
		r.mu.Unlock()
		err := r.writeFence(context.Background(), room, latest)
		r.mu.Lock()
		landed := err == nil
		if landed {
			f.unadvertised, f.retrying = false, false
			if _, active := r.rooms[room]; !active {
				r.dropFenceIfIdleLocked(room)
			}
		}
		r.mu.Unlock()
		f.io.Unlock()
		if landed {
			r.log.Info("relay advertised a load fence after retrying", "room", room, "attempts", attempts)
			return
		}
	}
}

// writeFence advertises this instance's latest fence deadline for room, or
// removes its field when latest is zero. Caller holds the fence's io lock.
func (r *Relay) writeFence(ctx context.Context, room string, latest time.Time) error {
	wctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), loadFenceWriteTimeout)
	defer cancel()
	key := loadsKey(room)
	field := strconv.FormatUint(r.clientID, 10)
	if latest.IsZero() {
		return r.client.HDel(wctx, key, field).Err()
	}
	_, err := r.client.TxPipelined(wctx, func(p goredis.Pipeliner) error {
		p.HSet(wctx, key, field, latest.Unix())
		p.Expire(wctx, key, loadFenceMax)
		return nil
	})
	return err
}

// loadFenced reports whether any instance holds a live load fence on room.
func loadFenced(ctx context.Context, c goredis.Cmdable, room string, nowSecs int64) (bool, error) {
	fields, err := c.HGetAll(ctx, loadsKey(room)).Result()
	if err != nil {
		return false, err
	}
	for _, v := range fields {
		if d, err := strconv.ParseInt(v, 10, 64); err == nil && d > nowSecs {
			return true, nil
		}
	}
	return false, nil
}
