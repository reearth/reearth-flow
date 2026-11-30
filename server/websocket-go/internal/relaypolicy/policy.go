// Package relaypolicy holds the delivery rules both relays share: how a failed
// write is retried, and what the reader does with an entry it could not inject.
package relaypolicy

import (
	"context"
	"errors"
	"math"
	"sync/atomic"
	"time"

	"github.com/reearth/ygo/awareness"
	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
	ygows "github.com/reearth/ygo/provider/websocket"
)

// WriteRetryDelays spaces the retries of a failed batched write, about 2 s in
// all. A retry after a write that landed but lost its reply duplicates entries,
// which Yjs ignores.
var WriteRetryDelays = []time.Duration{100 * time.Millisecond, 400 * time.Millisecond, 1600 * time.Millisecond}

// DrainBudget bounds a writer's work once its room deactivates, which
// RoomDeactivated waits for. Batches it cannot write in time are dropped.
const DrainBudget = 5 * time.Second

// Drain is one writer's shutdown deadline. Its writes outlive the room's
// context, since a room's last edits are published just before it deactivates,
// but only for DrainBudget from the moment that context is cancelled: the batch
// in flight then, batches taken off the queue after, and the final drain all
// share it. Use it from the writer goroutine; Close it when the writer exits.
type Drain struct {
	ctx    context.Context
	cancel context.CancelFunc
	stop   func() bool
	until  atomic.Int64 // unix nanoseconds; zero while the room is active
}

// NewDrain starts the deadline clock for a writer whose room lives as long as room.
func NewDrain(room context.Context) *Drain {
	d := &Drain{}
	d.ctx, d.cancel = context.WithCancel(context.WithoutCancel(room))
	d.stop = context.AfterFunc(room, func() {
		d.until.Store(time.Now().Add(DrainBudget).UnixNano())
		time.AfterFunc(DrainBudget, d.cancel)
	})
	return d
}

// Context is what writes run under: never cancelled while the room is active,
// and cancelled DrainBudget after it deactivates, cutting an attempt in flight.
func (d *Drain) Context() context.Context { return d.ctx }

// Wait sleeps delay before a retry and reports whether to make it: false when
// the deadline would pass first, or passes during the wait.
func (d *Drain) Wait(delay time.Duration) bool {
	if n := d.until.Load(); n != 0 && time.Until(time.Unix(0, n)) <= delay {
		return false
	}
	t := time.NewTimer(delay)
	defer t.Stop()
	select {
	case <-t.C:
		return d.ctx.Err() == nil
	case <-d.ctx.Done():
		return false
	}
}

// Close releases the deadline's resources.
func (d *Drain) Close() {
	d.stop()
	d.cancel()
}

// InjectOutcome is what the reader does with an entry after injecting it.
type InjectOutcome int

const (
	// Applied: the room took it, or there was nothing to apply. Move past it.
	Applied InjectOutcome = iota
	// Skip: the room can never apply it. Move past it so it cannot wedge the room.
	Skip
	// Retry: a transient failure. Keep the cursor before it and read it again.
	Retry
	// Stop: the server is shutting down. Stop where the reader is.
	Stop
)

// ClassifyInject decides what the error from injecting in means for the reader.
// An entry is skipped only when its payload fails on its own, since the server
// returns the same decoder errors when the room's stored document fails to load,
// and that must be retried.
func ClassifyInject(ctx context.Context, in cluster.Inbound, err error) InjectOutcome {
	switch {
	case err == nil:
		return Applied
	case ctx.Err() != nil, errors.Is(err, context.Canceled), errors.Is(err, ygows.ErrServerShutdown):
		return Stop
	case errors.Is(err, ygows.ErrInvalidUpdate), errors.Is(err, ygows.ErrUpdateTooLarge),
		errors.Is(err, ygows.ErrInvalidRoomName):
		return Skip
	case payloadInvalid(in):
		return Skip
	default:
		return Retry
	}
}

// payloadInvalid reports whether in's payload fails to apply even to an empty
// document or awareness state, so no room can ever take it. It runs only after
// an Inject has failed, so the happy path pays nothing for it.
func payloadInvalid(in cluster.Inbound) bool {
	switch in.Kind {
	case cluster.KindSync:
		// No pending cap, as ygo's VersionedPersistence.AppendUpdate asks of a
		// scratch check: without the room's state an incremental update parks
		// every dependent item, and a bare document refuses past 100,000 of them,
		// which would skip a large update the room can take.
		scratch := crdt.New(crdt.WithMaxPendingItems(math.MaxInt))
		_, _, err := crdt.ApplyUpdateV1Held(scratch, in.Data, nil)
		return err != nil
	case cluster.KindAwareness:
		_, err := awareness.New(0).ApplyUpdateWith(in.Data, nil, awareness.ApplyOptions{Foreign: true})
		return err != nil
	default:
		return false
	}
}
