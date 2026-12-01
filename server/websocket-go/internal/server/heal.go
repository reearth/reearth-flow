package server

import (
	"context"
	"sync"
	"time"

	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"

	"github.com/reearth/reearth-flow/websocket-go/internal/relaypolicy"
)

// A copy of a room that missed an edit parks every later edit that builds on it,
// in the room and in the browsers connected to it. The periodic sync heals such
// a copy from storage, backing off while it stays parked.
const (
	healFirstRetry = 30 * time.Second
	healMaxRetry   = 15 * time.Minute
)

// gapTaker is a relay that hands over, once, the updates for a room that failed
// to reach the other instances.
type gapTaker interface {
	TakeOutboundGap(room string) (relaypolicy.Lost, bool)
}

// healer tracks, per room, the heal in flight and when the next may start.
type healer struct {
	now func() time.Time

	mu      sync.Mutex
	rooms   map[string]*healState
	active  int
	idle    chan struct{} // closed when active drops to 0; nil while none waits
	stopped bool
}

type healState struct {
	doc     *crdt.Doc // the load the backoff belongs to; a reload starts afresh
	running bool
	next    time.Time
	retry   time.Duration
}

func newHealer() *healer {
	return &healer{now: time.Now, rooms: map[string]*healState{}}
}

// start reports whether a heal of room's loaded doc may begin now, and marks it
// running. A room reloaded since its last heal does not wait out the backoff of
// the copy it replaced: ygo gives every load a new doc.
func (h *healer) start(room string, doc *crdt.Doc, parked bool) bool {
	h.mu.Lock()
	defer h.mu.Unlock()
	st := h.rooms[room]
	if !parked {
		if st != nil && !st.running {
			delete(h.rooms, room)
		}
		return false
	}
	if h.stopped {
		return false
	}
	if st != nil && st.doc != doc && !st.running {
		st = nil
	}
	if st == nil {
		st = &healState{doc: doc}
		h.rooms[room] = st
	}
	if st.running || h.now().Before(st.next) {
		return false
	}
	st.running = true
	h.active++
	return true
}

// finish ends room's heal. A room still parked waits twice as long as last
// time before the next, up to healMaxRetry; a healed room starts afresh.
func (h *healer) finish(room string, parked bool) {
	h.mu.Lock()
	defer h.mu.Unlock()
	h.active--
	if h.active == 0 && h.idle != nil {
		close(h.idle)
		h.idle = nil
	}
	st := h.rooms[room]
	if st == nil {
		return
	}
	st.running = false
	if !parked {
		delete(h.rooms, room)
		return
	}
	st.retry = min(max(2*st.retry, healFirstRetry), healMaxRetry)
	st.next = h.now().Add(st.retry)
}

// forget drops the state of rooms no longer loaded.
func (h *healer) forget(loaded []string) {
	keep := make(map[string]struct{}, len(loaded))
	for _, room := range loaded {
		keep[room] = struct{}{}
	}
	h.mu.Lock()
	defer h.mu.Unlock()
	for room, st := range h.rooms {
		if _, ok := keep[room]; !ok && !st.running {
			delete(h.rooms, room)
		}
	}
}

// stop refuses new heals and waits for those in flight until ctx ends.
func (h *healer) stop(ctx context.Context) {
	h.mu.Lock()
	h.stopped = true
	h.mu.Unlock()
	h.waitIdle(ctx)
}

// waitIdle waits until no heal is in flight or ctx ends.
func (h *healer) waitIdle(ctx context.Context) {
	h.mu.Lock()
	if h.active == 0 {
		h.mu.Unlock()
		return
	}
	if h.idle == nil {
		h.idle = make(chan struct{})
	}
	idle := h.idle
	h.mu.Unlock()
	select {
	case <-idle:
	case <-ctx.Done():
	}
}

// isParked reports whether doc holds items or deletions waiting on an edit it
// has not received.
func isParked(doc *crdt.Doc) bool {
	ps := doc.PendingStats()
	return ps.Items > 0 || ps.DeleteRanges > 0
}

// healRooms republishes rooms whose updates the relay lost and starts a heal
// for each room whose copy is parked.
func (s *Server) healRooms(ctx context.Context) {
	if s.shuttingDown.Load() {
		return
	}
	rooms := s.ws.Rooms()
	for _, room := range rooms {
		doc := s.ws.GetDoc(room)
		if doc == nil {
			continue
		}
		s.republishIfGap(ctx, room)
		if s.heals.start(room, doc, isParked(doc)) {
			go s.healRoom(ctx, room)
		}
	}
	s.heals.forget(rooms)
}

// republishIfGap sends the other instances the updates for room that the relay
// lost. They are published themselves, since the loaded copy may be a reload
// that never had them; a relay that kept too many to hold sends what this
// instance has instead. A republish the relay loses is kept for the next tick.
//
// The relays do not hand an instance its own entries back (Redis only briefly
// after an activation), so the same updates are first applied to the loaded
// copy here, or a reload that lacks them would stay behind.
func (s *Server) republishIfGap(ctx context.Context, room string) {
	if s.gaps == nil {
		return
	}
	lost, ok := s.gaps.TakeOutboundGap(room)
	if !ok {
		return
	}
	update, err := lost.Update()
	if err != nil {
		s.log.Warn("merging a room's lost updates failed; republishing its state instead", "room", room, "err", err)
		update = nil
	}
	var stored []byte
	full := lost.Overflow() || err != nil
	if full {
		stored = s.storedForRepublish(ctx, room)
	}
	s.applyLocally(ctx, room, update, stored)
	parts := [][]byte{update}
	if full {
		if doc := s.ws.GetDoc(room); doc != nil {
			parts = append(parts, encodeFullState(doc))
		}
		parts = append(parts, stored)
	}
	for _, data := range parts {
		if len(data) == 0 {
			continue
		}
		if err := s.relay.Publish(ctx, cluster.Outbound{Room: room, Kind: cluster.KindSync, Data: data}); err != nil {
			s.log.Warn("republishing a room the relay lost updates for failed", "room", room, "err", err)
			return
		}
	}
	s.log.Info("republished the updates the relay lost for a room", "room", room, "full_state", full)
}

// storedForRepublish is room's stored state, which holds every update this
// instance has persisted, for a republish whose lost updates were not all kept.
func (s *Server) storedForRepublish(ctx context.Context, room string) []byte {
	if s.stored == nil {
		return nil
	}
	state, err := s.stored(ctx, room)
	if err != nil {
		s.log.Warn("reading a room's stored state to republish it failed", "room", room, "err", err)
	}
	return state
}

// applyLocally applies updates to room's loaded copy the way a relay entry is
// applied: local peers receive what was new and it is not republished. A copy
// that already holds an update is left as it is. A room no longer loaded is not
// loaded again for this.
func (s *Server) applyLocally(ctx context.Context, room string, updates ...[]byte) {
	for _, data := range updates {
		if len(data) == 0 {
			continue
		}
		if s.shuttingDown.Load() || s.ws.GetDoc(room) == nil {
			return
		}
		if err := s.ws.Inject(ctx, cluster.Inbound{Room: room, Kind: cluster.KindSync, Data: data}); err != nil {
			s.log.Warn("applying a room's lost updates to its loaded copy failed", "room", room, "err", err)
		}
	}
}

// healRoom folds room's stored state into its copy and logs whether that left
// anything parked.
func (s *Server) healRoom(ctx context.Context, room string) {
	parked := true
	defer func() { s.heals.finish(room, parked) }()
	ran, err := s.injectStored(ctx, room)
	if err != nil {
		s.log.Warn("healing a parked room from storage failed", "room", room, "err", err)
	}
	doc := s.ws.GetDoc(room)
	if doc == nil {
		parked = false // unloaded: the next load starts from storage
		return
	}
	if !isParked(doc) {
		parked = false
		if ran {
			s.log.Info("healed a room whose copy had missed an edit, from storage", "room", room)
		}
		return
	}
	ps := doc.PendingStats()
	s.log.Warn("a room's copy is still parked; an edit it builds on is missing from storage",
		"room", room, "parked", ps.Items, "parked_deletes", ps.DeleteRanges, "awaiting_clients", len(ps.MissingFor))
}

// injectStored applies room's stored state to the loaded room the way a relay
// entry is applied: local peers receive what was new and it is not republished.
func (s *Server) injectStored(ctx context.Context, room string) (bool, error) {
	if s.stored == nil || s.shuttingDown.Load() || s.ws.GetDoc(room) == nil {
		return false, nil
	}
	state, err := s.stored(ctx, room)
	if err != nil || len(state) == 0 {
		return false, err
	}
	// Inject loads a room that is not resident, so check again just before it.
	if s.shuttingDown.Load() || s.ws.GetDoc(room) == nil {
		return false, nil
	}
	return true, s.ws.Inject(ctx, cluster.Inbound{Room: room, Kind: cluster.KindSync, Data: state})
}
