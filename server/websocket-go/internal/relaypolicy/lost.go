package relaypolicy

import (
	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
)

// LostCap bounds the lost sync updates a room keeps for its republish. Past it
// the room keeps only the fact that it lost one.
const LostCap = 8 << 20

// Lost is what a room's relay failed to deliver to the other instances: the
// sync updates themselves, so a republish carries exactly what they miss,
// whichever copy of the room is loaded by then. Awareness is not kept, since
// clients renew it.
type Lost struct {
	updates  [][]byte
	size     int
	overflow bool // a lost sync update was not kept
}

// Add records a lost update.
func (l *Lost) Add(kind cluster.Kind, data []byte) {
	if kind != cluster.KindSync || len(data) == 0 {
		return
	}
	if l.overflow || l.size+len(data) > LostCap {
		l.overflow = true
		l.updates, l.size = nil, 0
		return
	}
	l.updates = append(l.updates, data)
	l.size += len(data)
}

// Absorb moves other's losses into l, leaving other empty.
func (l *Lost) Absorb(other *Lost) {
	if other.overflow {
		l.overflow = true
	}
	for _, u := range other.updates {
		l.Add(cluster.KindSync, u)
	}
	*other = Lost{}
}

// Any reports whether a sync update was lost.
func (l *Lost) Any() bool { return l.overflow || len(l.updates) > 0 }

// Take returns the losses and clears l.
func (l *Lost) Take() Lost {
	out := *l
	*l = Lost{}
	return out
}

// Overflow reports whether some lost update was not kept, so the room's state
// must be republished in full.
func (l Lost) Overflow() bool { return l.overflow }

// Update merges the kept updates into one, or returns nil when none were kept.
func (l Lost) Update() ([]byte, error) {
	switch len(l.updates) {
	case 0:
		return nil, nil
	case 1:
		return l.updates[0], nil
	}
	return crdt.MergeUpdatesV1(l.updates...)
}
