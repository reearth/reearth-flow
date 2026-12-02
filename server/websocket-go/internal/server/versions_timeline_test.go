package server

import (
	"context"
	"fmt"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/reearth/ygo/crdt"
	"github.com/reearth/ygo/persistence"
	ygsync "github.com/reearth/ygo/sync"

	"github.com/reearth/reearth-flow/websocket-go/internal/versions"
)

// timelineEditor is one browser tab in the timeline: it keeps its document
// across reconnects, as y-websocket does.
type timelineEditor struct {
	t   *testing.T
	ts  *httptest.Server
	doc *crdt.Doc
	c   *e2eClient
}

// open connects the tab, re-sending what it already holds, as a reconnecting
// browser does.
func (e *timelineEditor) open() {
	e.t.Helper()
	c := dialE2E(e.t, e.ts, versionRoom+"?user=alice", 101)
	c.doc = e.doc
	c.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(e.doc, nil)))
	c.completeHandshake()
	e.c = c
}

func (e *timelineEditor) leave() { e.c.close() }

// set writes key=value into the "params" map, as the editor writes a node's
// parameter or measured size.
func (e *timelineEditor) set(key string, value any) {
	m := e.doc.GetMap("params")
	before := e.doc.StateVector()
	e.doc.Transact(func(txn *crdt.Transaction) { m.Set(txn, key, value) })
	e.c.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(e.doc, before)))
}

func serverParam(s *Server, key string) any {
	doc := s.WSProvider().GetDoc(versionRoom)
	if doc == nil {
		return nil
	}
	v, _ := doc.GetMap("params").Get(key)
	return v
}

// newTimeline is a server with versions folding within merge, persisting to
// memory, and alice's tab, not yet connected. The periodic trigger is off:
// every version comes from an action or the last peer leaving.
func newTimeline(t *testing.T, merge time.Duration) (*Server, versions.Store, *memVersions, *timelineEditor) {
	t.Helper()
	mem := persistence.NewMemoryPersistence()
	// RoomIdleTimeout 0: the room unloads as its last peer leaves, which is
	// what the default 1 minute does once it passes.
	s := NewWithPersistence(context.Background(), testConfig(), mem)
	snaps := &memVersions{}
	store := versions.NewMemoryStore()
	enableTestVersions(s, store, snaps, 0, merge)
	s.stored = func(ctx context.Context, room string) ([]byte, error) {
		res, err := mem.Load(ctx, room)
		return res.Update, err
	}
	ts := httptest.NewServer(s.Handler())
	t.Cleanup(ts.Close)
	return s, store, snaps, &timelineEditor{t: t, ts: ts, doc: crdt.New(crdt.WithClientID(101))}
}

// waitApplied waits until the server's copy holds key=want and the edit is in
// the change record. The server applies an edit before recording it, so a save
// made as soon as the value shows would not see the edit yet.
func waitApplied(t *testing.T, s *Server, store versions.Store, key string, want any) {
	t.Helper()
	waitFor(t, fmt.Sprintf("%s=%v on the server", key, want), func() bool {
		return fmt.Sprint(serverParam(s, key)) == fmt.Sprint(want)
	})
	waitFor(t, fmt.Sprintf("the edit %s=%v to be recorded", key, want), func() bool {
		_, ok := record(t, s, store)
		return ok
	})
}

// saveAs is what the API calls for a debug run ("run") or Ctrl+S ("save").
func saveAs(t *testing.T, s *Server, label string) {
	t.Helper()
	if _, err := s.SaveVersion(context.Background(), versionRoom, label); err != nil {
		t.Fatalf("SaveVersion(%q): %v", label, err)
	}
}

// TestVersions_SessionTimeline plays one editing session through the server
// and reports how many versions each step saves, by label. With a merge
// window longer than the session, every automatic version folds into the
// first one; only a manual save opens a new row, and a run after it another.
func TestVersions_SessionTimeline(t *testing.T) {
	t.Parallel()

	ctx := context.Background()
	s, store, snaps, ed := newTimeline(t, time.Hour)
	applied := func(key string, want any) { t.Helper(); waitApplied(t, s, store, key, want) }
	action := func(label string) { t.Helper(); saveAs(t, s, label) }
	// leaveAndUnload closes the tab and waits for the save on the last peer
	// leaving, if any.
	leaveAndUnload := func() {
		t.Helper()
		ed.leave()
		waitFor(t, "the room to unload", func() bool { return s.WSProvider().GetDoc(versionRoom) == nil })
		time.Sleep(100 * time.Millisecond) // let OnLastPeer start its save
		if err := s.WaitVersions(ctx); err != nil {
			t.Fatal(err)
		}
	}

	type row struct {
		step string
		want map[string]int
		got  map[string]int
	}
	var rows []row
	seen := 0
	step := func(name string, want map[string]int, do func()) {
		t.Helper()
		do()
		got := map[string]int{}
		all := snaps.all()
		for _, v := range all[seen:] {
			got[v.Label]++
		}
		seen = len(all)
		rows = append(rows, row{name, want, got})
	}
	none := map[string]int{}

	step("open, run without editing", none, func() {
		ed.open()
		action("run")
	})
	step("change a param, run", map[string]int{"run": 1}, func() {
		ed.set("a", 1)
		applied("a", 1)
		action("run")
	})
	step("run again, no edit", none, func() { action("run") })
	step("tweak-run loop x3", none, func() {
		for _, v := range []int{2, 3, 4} {
			ed.set("a", v)
			applied("a", v)
			action("run")
		}
	})
	step("change a param and change it back, run", none, func() {
		ed.set("a", 5)
		applied("a", 5)
		ed.set("a", 4)
		applied("a", 4)
		action("run")
	})
	step("first measured size, run", none, func() {
		ed.set("width", 100)
		applied("width", 100)
		action("run")
	})
	step("re-write identical measured size, run", none, func() {
		ed.set("width", 100)
		waitFor(t, "the rewrite to be recorded", func() bool {
			_, ok := record(t, s, store)
			return ok
		})
		action("run")
	})
	step("Ctrl+S right after a run", none, func() {
		action("save")
		if l := snaps.all()[0].Label; l != "save" {
			t.Errorf("label = %q; Ctrl+S must close the run's row as the save", l)
		}
	})
	step("change a param, leave (room unloads)", map[string]int{"auto": 1}, func() {
		ed.set("a", 6)
		applied("a", 6)
		leaveAndUnload()
	})
	step("reopen, look, leave", none, func() {
		ed.open()
		leaveAndUnload()
	})
	step("reopen, nudge once, leave", none, func() {
		ed.open()
		ed.set("a", 7)
		applied("a", 7)
		leaveAndUnload()
	})
	step("reopen, edit, run, leave", none, func() {
		ed.open()
		ed.set("a", 8)
		applied("a", 8)
		action("run")
		leaveAndUnload()
	})
	step("reopen, Ctrl+S after an edit", map[string]int{"save": 1}, func() {
		ed.open()
		ed.set("a", 9)
		applied("a", 9)
		action("save")
	})
	step("edit, run after a save", map[string]int{"run": 1}, func() {
		ed.set("a", 10)
		applied("a", 10)
		action("run")
	})

	var b strings.Builder
	fmt.Fprintf(&b, "\n%-44s %-18s %s\n", "step", "versions saved", "expected")
	total := 0
	for _, r := range rows {
		fmt.Fprintf(&b, "%-44s %-18s %s\n", r.step, fmt.Sprint(r.got), fmt.Sprint(r.want))
		for _, n := range r.got {
			total += n
		}
	}
	fmt.Fprintf(&b, "total versions: %d\n", total)
	t.Log(b.String())
	for _, r := range rows {
		if fmt.Sprint(r.got) != fmt.Sprint(r.want) {
			t.Errorf("%s: versions %v, want %v", r.step, r.got, r.want)
		}
	}
}

// TestVersions_SessionTimeline_WindowRunsOut: a run once the open automatic
// row is older than the window opens a new row.
func TestVersions_SessionTimeline_WindowRunsOut(t *testing.T) {
	t.Parallel()

	s, store, snaps, ed := newTimeline(t, 50*time.Millisecond)
	ed.open()
	ed.set("a", 1)
	waitApplied(t, s, store, "a", 1)
	saveAs(t, s, "run")
	time.Sleep(100 * time.Millisecond)
	ed.set("a", 2)
	waitApplied(t, s, store, "a", 2)
	saveAs(t, s, "run")
	if n := len(snaps.all()); n != 2 {
		t.Fatalf("versions = %d, want 2: the window ran out", n)
	}
}
