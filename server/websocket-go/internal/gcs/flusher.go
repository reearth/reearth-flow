package gcs

import (
	"context"
	"time"
)

// Flusher implements the redis.Flusher seam (FlushRoom): when this node is the
// last active instance for a room, FlushRoom persists the in-memory doc state to
// GCS before the stream is deleted.
//
// FlushRoom MUST hold read:lock:{room} for its critical section so the relay's
// subsequent stream-delete cannot race a reader catching up.
type Flusher struct {
	adapter *Adapter
	locker  Locker
	stateOf func(room string) []byte
	lockTTL time.Duration
}

// FlusherOptions configure a Flusher.
type FlusherOptions struct {
	Adapter *Adapter
	// Locker fences the read lock. Nil means no fencing — the flush still runs.
	// The Locker carries its own owner token, so the flusher does not need one.
	Locker Locker
	// StateOf returns the room's current in-memory doc state as a single V1
	// update, or nil to rebuild the checkpoint from storage instead (no doc is
	// resident). Either way the checkpoint is a union with the stored state.
	StateOf func(room string) []byte
}

const defaultReadLockTTL = 30 * time.Second

// NewFlusher builds a Flusher.
func NewFlusher(opts FlusherOptions) *Flusher {
	return &Flusher{
		adapter: opts.Adapter,
		locker:  opts.Locker,
		stateOf: opts.StateOf,
		lockTTL: defaultReadLockTTL,
	}
}

// readLockName is the per-doc read lock the flusher holds across persistence.
// Phase-invariant — never folder-prefixed.
func readLockName(room string) string { return "read:lock:" + room }

// FlushRoom persists the room's current in-memory state to GCS while holding
// read:lock:{room}. No-op when there is no resident state.
func (f *Flusher) FlushRoom(ctx context.Context, room string) error {
	_, err := f.CheckpointLive(ctx, room)
	return err
}

// CheckpointLive is FlushRoom that also reports whether it wrote the resident
// document (true) or not (false): none was resident and the checkpoint was
// rebuilt from storage, or a rollback dropped it. The relay trims a stream only
// after the former.
func (f *Flusher) CheckpointLive(ctx context.Context, room string) (live bool, err error) {
	err = f.withReadLock(ctx, room, func(ctx context.Context) error {
		live = false
		// Write the COMPLETE state as doc_v2 (not an incremental update): the Rust
		// reader loads doc_v2 alone and folds no tail updates, so a Go-flushed room
		// must leave a complete doc_v2 for cross-implementation cold-loads.
		//
		// The rollback marks must be read before the state that is written is
		// taken: a rollback that commits after that point removed edits the state
		// still carries, and marks read later, under the doc lock, would already
		// include it. So a resident doc is probed first, then the marks are read,
		// then the state is taken again. Probing first keeps the usual evicted
		// case free of extra GCS reads, with SnapshotFromStore's doc lock still
		// the first thing it does.
		if f.stateOf != nil && len(f.stateOf(room)) > 0 {
			before, err := f.adapter.flushMarks(ctx, room)
			if err != nil {
				return err
			}
			if state := f.stateOf(room); len(state) > 0 {
				wrote, err := f.adapter.flushSnapshotSince(ctx, room, state, before)
				live = wrote
				return err
			}
		}
		// ygo removes the live doc from GetDoc before firing RoomDeactivated, so
		// StateOf is empty here. It first drained the per-update persistence worker,
		// so the full state is already in GCS: reconstruct it and write doc_v2.
		return f.adapter.SnapshotFromStore(ctx, room)
	})
	return live && err == nil, err
}

// withReadLock runs fn while holding read:lock:{room}. The lock is best-effort:
// if the lock store is unreachable or the key is already held, fn still proceeds
// (the relay re-checks active instances before deleting, and AppendUpdate is
// idempotent). TryWithLock never releases a lock it did not acquire.
func (f *Flusher) withReadLock(ctx context.Context, room string, fn func(context.Context) error) error {
	if f.locker == nil {
		return fn(ctx)
	}
	return f.locker.TryWithLock(ctx, readLockName(room), f.lockTTL, fn)
}
