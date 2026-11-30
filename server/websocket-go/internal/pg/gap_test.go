package pg

import (
	"testing"
	"time"
)

// TestTakeOutboundGap_ReportsALossOnce: a lost update is reported once, so the
// room is republished once per loss.
func TestTakeOutboundGap_ReportsALossOnce(t *testing.T) {
	t.Parallel()
	pool := newPool(t)

	relay := startRelayOn(t, &faultyQ{Pool: pool, failLeft: -1}, &fakeSink{})
	relay.RoomActivated(deliveryRoom)
	if relay.TakeOutboundGap(deliveryRoom) {
		t.Fatal("a gap was reported before any update was lost")
	}

	publishSync(t, relay, 7)
	eventually(t, 8*time.Second, "the room to be flagged", func() bool { return relay.OutboundGap(deliveryRoom) })
	if !relay.TakeOutboundGap(deliveryRoom) {
		t.Fatal("the lost update was not reported")
	}
	if relay.OutboundGap(deliveryRoom) || relay.TakeOutboundGap(deliveryRoom) {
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
		relay, _ := reloadingRoom(t, func(r *Relay, old *roomState) {
			r.markGap(deliveryRoom, old, "test", nil)
		})
		if !relay.TakeOutboundGap(deliveryRoom) {
			t.Fatal("the replaced room's loss was not reported")
		}
	})
	t.Run("lost while the replaced room drains", func(t *testing.T) {
		t.Parallel()
		relay, old := reloadingRoom(t, func(*Relay, *roomState) {})
		relay.markGap(deliveryRoom, old, "test", nil)
		if !relay.TakeOutboundGap(deliveryRoom) {
			t.Fatal("the replaced room's loss was not reported")
		}
	})
}

// reloadingRoom activates deliveryRoom, runs lose on its state, then marks that
// state evicting and activates the room again, as a reload during an eviction does.
func reloadingRoom(t *testing.T, lose func(*Relay, *roomState)) (*Relay, *roomState) {
	t.Helper()
	relay := startRelay(t, newPool(t), &fakeSink{}, nil)
	relay.RoomActivated(deliveryRoom)
	relay.mu.Lock()
	old := relay.rooms[deliveryRoom]
	relay.mu.Unlock()
	lose(relay, old)
	relay.mu.Lock()
	old.evicting = true // its RoomDeactivated is under way
	relay.mu.Unlock()
	t.Cleanup(func() { old.cancel(); old.wg.Wait() })
	relay.RoomActivated(deliveryRoom)
	t.Cleanup(func() { relay.RoomDeactivated(deliveryRoom) })
	return relay, old
}
