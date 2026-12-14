package relaypolicy

import (
	"bytes"
	"testing"

	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
)

func textUpdate(s string) []byte {
	doc := crdt.New()
	txt := doc.GetText("content")
	doc.Transact(func(txn *crdt.Transaction) { txt.Insert(txn, 0, s, nil) })
	return crdt.EncodeStateAsUpdateV1(doc, nil)
}

func TestLost(t *testing.T) {
	t.Parallel()
	t.Run("keeps sync updates and merges them into one", func(t *testing.T) {
		t.Parallel()
		var l Lost
		l.Add(cluster.KindSync, textUpdate("a"))
		l.Add(cluster.KindSync, textUpdate("b"))
		taken := l.Take()
		if l.Any() {
			t.Fatal("Take left the losses in place")
		}
		update, err := taken.Update()
		if err != nil {
			t.Fatal(err)
		}
		doc := crdt.New()
		if err := crdt.ApplyUpdateV1(doc, update, nil); err != nil {
			t.Fatal(err)
		}
		if got := doc.GetText("content").ToString(); len(got) != 2 {
			t.Fatalf("merged update holds %q, want both lost edits", got)
		}
	})
	t.Run("ignores awareness", func(t *testing.T) {
		t.Parallel()
		var l Lost
		l.Add(cluster.KindAwareness, []byte{1})
		if l.Any() {
			t.Fatal("a lost awareness update was kept")
		}
	})
	t.Run("past the cap keeps only the fact of a loss", func(t *testing.T) {
		t.Parallel()
		var l Lost
		l.Add(cluster.KindSync, []byte{1})
		l.Add(cluster.KindSync, make([]byte, LostCap))
		l.Add(cluster.KindSync, []byte{2})
		taken := l.Take()
		if !taken.Overflow() {
			t.Fatal("losses past the cap were not reported as overflow")
		}
		if update, _ := taken.Update(); update != nil {
			t.Fatalf("an overflowed loss kept %d bytes", len(update))
		}
	})
	t.Run("absorbs another state's losses", func(t *testing.T) {
		t.Parallel()
		var old, next Lost
		old.Add(cluster.KindSync, []byte{7})
		next.Absorb(&old)
		if old.Any() {
			t.Fatal("the absorbed losses stayed behind")
		}
		if update, _ := next.Take().Update(); !bytes.Equal(update, []byte{7}) {
			t.Fatalf("absorbed %v, want [7]", update)
		}
	})
}
