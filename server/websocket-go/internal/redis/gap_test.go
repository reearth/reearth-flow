package redis

import (
	"bytes"
	"context"
	"testing"
	"time"

	"github.com/reearth/ygo/cluster"
)

// takeUpdate takes room's losses and returns the update they merge into.
func takeUpdate(t *testing.T, r *Relay, room string) ([]byte, bool) {
	t.Helper()
	lost, ok := r.TakeOutboundGap(room)
	if !ok {
		return nil, false
	}
	update, err := lost.Update()
	if err != nil {
		t.Fatalf("merging the lost updates: %v", err)
	}
	return update, true
}

// TestTakeOutboundGap_ReportsALossOnce: a lost update is returned once, so the
// room republishes it once per loss.
func TestTakeOutboundGap_ReportsALossOnce(t *testing.T) {
	t.Parallel()
	_, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	const room = "heal-gap"

	relay := mustRelay(t, mr.Addr())
	relay.client.AddHook(&failXAdd{left: -1})
	t.Cleanup(func() { _ = relay.Close() })
	if err := relay.Start(ctx, &fakeSink{}); err != nil {
		t.Fatal(err)
	}
	relay.RoomActivated(room)
	if _, ok := relay.TakeOutboundGap(room); ok {
		t.Fatal("a gap was reported before any update was lost")
	}

	publish(t, relay, room, 7)
	waitFor(t, 10*time.Second, func() bool { return relay.OutboundGap(room) })
	update, ok := takeUpdate(t, relay, room)
	if !ok || !bytes.Equal(update, []byte{7}) {
		t.Fatalf("took %v (reported %v), want the lost update [7]", update, ok)
	}
	if _, ok := relay.TakeOutboundGap(room); relay.OutboundGap(room) || ok {
		t.Fatal("the gap was reported again after it was taken")
	}
}

// TestTakeOutboundGap_IgnoresLostAwareness: clients renew awareness, so a lost
// awareness update needs no republish.
func TestTakeOutboundGap_IgnoresLostAwareness(t *testing.T) {
	t.Parallel()
	relay, old := reloadingRoom(t, "gap-awareness", func(*Relay, *roomState) {})
	relay.markGap("gap-awareness", old, []writeItem{{kind: cluster.KindAwareness, data: []byte{1}}}, "test", nil)
	if _, ok := relay.TakeOutboundGap("gap-awareness"); ok {
		t.Fatal("a lost awareness update was reported for republishing")
	}
}

// TestTakeOutboundGap_SurvivesAReload: a room reloaded while its state is still
// evicting gets a new state, which may have loaded before the lost update was
// stored. The replaced room's lost updates, before or after the reload, are
// returned for the replacement to republish.
func TestTakeOutboundGap_SurvivesAReload(t *testing.T) {
	t.Parallel()
	lose := func(r *Relay, room string, rs *roomState, b byte) {
		r.markGap(room, rs, []writeItem{{kind: cluster.KindSync, data: []byte{b}}}, "test", nil)
	}
	t.Run("lost before the reload", func(t *testing.T) {
		t.Parallel()
		relay, _ := reloadingRoom(t, "gap-reload-before", func(r *Relay, old *roomState) {
			lose(r, "gap-reload-before", old, 1)
		})
		if update, ok := takeUpdate(t, relay, "gap-reload-before"); !ok || !bytes.Equal(update, []byte{1}) {
			t.Fatalf("took %v (reported %v), want the replaced room's lost update [1]", update, ok)
		}
	})
	t.Run("lost while the replaced room drains", func(t *testing.T) {
		t.Parallel()
		relay, old := reloadingRoom(t, "gap-reload-after", func(*Relay, *roomState) {})
		lose(relay, "gap-reload-after", old, 2)
		if update, ok := takeUpdate(t, relay, "gap-reload-after"); !ok || !bytes.Equal(update, []byte{2}) {
			t.Fatalf("took %v (reported %v), want the replaced room's lost update [2]", update, ok)
		}
	})
}

// reloadingRoom activates room, runs lose on its state, then marks that state
// evicting and activates the room again, as a reload during an eviction does.
func reloadingRoom(t *testing.T, room string, lose func(*Relay, *roomState)) (*Relay, *roomState) {
	t.Helper()
	_, mr := newTestClient(t)
	ctx, cancel := context.WithCancel(context.Background())
	t.Cleanup(cancel)
	relay := startedRelay(t, ctx, mr.Addr(), &fakeSink{})
	relay.RoomActivated(room)
	relay.mu.Lock()
	old := relay.rooms[room]
	relay.mu.Unlock()
	lose(relay, old)
	relay.mu.Lock()
	old.evicting = true // its RoomDeactivated is under way
	relay.mu.Unlock()
	t.Cleanup(func() { old.cancel(); old.wg.Wait() })
	relay.RoomActivated(room)
	t.Cleanup(func() { relay.RoomDeactivated(room) })
	return relay, old
}
