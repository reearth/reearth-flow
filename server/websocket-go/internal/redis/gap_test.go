package redis

import (
	"context"
	"testing"
	"time"
)

// TestTakeOutboundGap_ReportsALossOnce: a lost update is reported once, so the
// room is republished once per loss.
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
	if relay.TakeOutboundGap(room) {
		t.Fatal("a gap was reported before any update was lost")
	}

	publish(t, relay, room, 7)
	waitFor(t, 10*time.Second, func() bool { return relay.OutboundGap(room) })
	if !relay.TakeOutboundGap(room) {
		t.Fatal("the lost update was not reported")
	}
	if relay.OutboundGap(room) || relay.TakeOutboundGap(room) {
		t.Fatal("the gap was reported again after it was taken")
	}
}

// TestTakeOutboundGap_SurvivesAReload: a room reloaded while its state is still
// evicting gets a new state, and the replaced room's losses, before or after the
// reload, are reported for the replacement.
func TestTakeOutboundGap_SurvivesAReload(t *testing.T) {
	t.Parallel()
	t.Run("lost before the reload", func(t *testing.T) {
		t.Parallel()
		relay, _ := reloadingRoom(t, "gap-reload-before", func(r *Relay, old *roomState) {
			r.markGap("gap-reload-before", old, "test", nil)
		})
		if !relay.TakeOutboundGap("gap-reload-before") {
			t.Fatal("the replaced room's loss was not reported")
		}
	})
	t.Run("lost while the replaced room drains", func(t *testing.T) {
		t.Parallel()
		relay, old := reloadingRoom(t, "gap-reload-after", func(*Relay, *roomState) {})
		relay.markGap("gap-reload-after", old, "test", nil)
		if !relay.TakeOutboundGap("gap-reload-after") {
			t.Fatal("the replaced room's loss was not reported")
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
