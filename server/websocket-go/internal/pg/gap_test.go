package pg

import (
	"bytes"
	"testing"
	"time"

	"github.com/reearth/ygo/cluster"
)

// takeUpdate takes the room's losses and returns the update they merge into.
func takeUpdate(t *testing.T, r *Relay) ([]byte, bool) {
	t.Helper()
	lost, ok := r.TakeOutboundGap(deliveryRoom)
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
	pool := newPool(t)

	relay := startRelayOn(t, &faultyQ{Pool: pool, failLeft: -1}, &fakeSink{})
	relay.RoomActivated(deliveryRoom)
	if _, ok := relay.TakeOutboundGap(deliveryRoom); ok {
		t.Fatal("a gap was reported before any update was lost")
	}

	publishSync(t, relay, 7)
	eventually(t, 8*time.Second, "the room to be flagged", func() bool { return relay.OutboundGap(deliveryRoom) })
	update, ok := takeUpdate(t, relay)
	if !ok || !bytes.Equal(update, []byte{7}) {
		t.Fatalf("took %v (reported %v), want the lost update [7]", update, ok)
	}
	if _, ok := relay.TakeOutboundGap(deliveryRoom); relay.OutboundGap(deliveryRoom) || ok {
		t.Fatal("the gap was reported again after it was taken")
	}
}

// TestTakeOutboundGap_IgnoresLostAwareness: clients renew awareness, so a lost
// awareness update needs no republish.
func TestTakeOutboundGap_IgnoresLostAwareness(t *testing.T) {
	t.Parallel()
	relay, old := reloadingRoom(t, func(*Relay, *roomState) {})
	relay.markGap(deliveryRoom, old, []writeItem{{kind: cluster.KindAwareness, data: []byte{1}}}, "test", nil)
	if _, ok := relay.TakeOutboundGap(deliveryRoom); ok {
		t.Fatal("a lost awareness update was reported for republishing")
	}
}

// TestTakeOutboundGap_SurvivesAReload: a room reloaded while its state is still
// evicting gets a new state, which may have loaded before the lost update was
// stored. The replaced room's lost updates, before or after the reload, are
// returned for the replacement to republish.
func TestTakeOutboundGap_SurvivesAReload(t *testing.T) {
	t.Parallel()
	lose := func(r *Relay, rs *roomState, b byte) {
		r.markGap(deliveryRoom, rs, []writeItem{{kind: cluster.KindSync, data: []byte{b}}}, "test", nil)
	}
	t.Run("lost before the reload", func(t *testing.T) {
		t.Parallel()
		relay, _ := reloadingRoom(t, func(r *Relay, old *roomState) { lose(r, old, 1) })
		if update, ok := takeUpdate(t, relay); !ok || !bytes.Equal(update, []byte{1}) {
			t.Fatalf("took %v (reported %v), want the replaced room's lost update [1]", update, ok)
		}
	})
	t.Run("lost while the replaced room drains", func(t *testing.T) {
		t.Parallel()
		relay, old := reloadingRoom(t, func(*Relay, *roomState) {})
		lose(relay, old, 2)
		if update, ok := takeUpdate(t, relay); !ok || !bytes.Equal(update, []byte{2}) {
			t.Fatalf("took %v (reported %v), want the replaced room's lost update [2]", update, ok)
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
