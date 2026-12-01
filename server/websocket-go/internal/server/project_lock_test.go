package server

import (
	"context"
	"errors"
	"math"
	"net/http/httptest"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	gws "github.com/gorilla/websocket"
	"github.com/reearth/ygo/cluster"
	"github.com/reearth/ygo/crdt"
	"github.com/reearth/ygo/persistence"
	ygsync "github.com/reearth/ygo/sync"
)

const lockRoom = "550e8400-e29b-41d4-a716-446655440000"

// insertText sends an edit from c, as a browser tab does.
func (c *e2eClient) insertText(s string) {
	txt := c.doc.GetText("content")
	before := c.doc.StateVector()
	c.doc.Transact(func(txn *crdt.Transaction) {
		txt.Insert(txn, txt.Len(), s, nil)
	})
	c.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(c.doc, before)))
}

// closeCode reads until the server closes c and returns the close code.
func (c *e2eClient) closeCode(t *testing.T) int {
	t.Helper()
	_ = c.conn.SetReadDeadline(time.Now().Add(3 * time.Second))
	for {
		if _, _, err := c.conn.ReadMessage(); err != nil {
			var ce *gws.CloseError
			if errors.As(err, &ce) {
				return ce.Code
			}
			t.Fatalf("connection ended without a close frame: %v", err)
		}
	}
}

func serverText(s *Server, room string) string {
	doc := s.WSProvider().GetDoc(room)
	if doc == nil {
		return ""
	}
	return doc.GetText("content").ToString()
}

func waitFor(t *testing.T, what string, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(3 * time.Second)
	for time.Now().Before(deadline) {
		if cond() {
			return
		}
		time.Sleep(10 * time.Millisecond)
	}
	t.Fatalf("timed out waiting for %s", what)
}

// storedLock is the room's signed lock entry, or ok == false when the room is
// not loaded or holds no signed entry.
func storedLock(s *Server, room string) (l projectLock, ok bool) {
	doc := s.WSProvider().GetDoc(room)
	if doc == nil {
		return projectLock{}, false
	}
	v, _ := doc.GetMap(metadataMapName).Get(projectLockKey)
	return s.signedLock(room, v)
}

// lockEntry is the document value the server writes for l.
func lockEntry(s *Server, room string, l projectLock) map[string]any {
	return map[string]any{"locked": l.Locked, "at": float64(l.At), "sig": s.lockSignature(room, l)}
}

// setLockEntry writes a lock entry from c, as a client editing the document
// could.
func (c *e2eClient) setLockEntry(v map[string]any) {
	m := c.doc.GetMap(metadataMapName)
	before := c.doc.StateVector()
	c.doc.Transact(func(txn *crdt.Transaction) {
		m.Set(txn, projectLockKey, v)
	})
	c.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(c.doc, before)))
}

func TestSignalLock_RefusesWritesFromPeersConnectedBeforeTheLock(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()

	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	// b keeps the room loaded after a is closed.
	b := dialE2E(t, ts, lockRoom, 202)
	defer b.close()
	b.completeHandshake()
	a.insertText("before")
	waitFor(t, "the edit before the lock", func() bool { return serverText(srv, lockRoom) == "before" })

	at := time.UnixMilli(1_700_000_000_000)
	if err := srv.SignalLock(context.Background(), lockRoom, true, at); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	if got, ok := storedLock(srv, lockRoom); !ok || got != (projectLock{Locked: true, At: at.UnixMilli()}) {
		t.Fatalf("stored lock = %+v, %v", got, ok)
	}

	a.insertText(" after")
	if code := a.closeCode(t); code != CloseProjectLocked {
		t.Fatalf("close code = %d, want %d", code, CloseProjectLocked)
	}
	if got := serverText(srv, lockRoom); got != "before" {
		t.Fatalf("server text = %q, want the locked write refused", got)
	}
}

func TestSignalLock_UnlockAcceptsWritesAgain(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()

	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	// Locking before the server has read a's handshake would refuse it.
	a.insertText("1")
	waitFor(t, "the edit before the lock", func() bool { return serverText(srv, lockRoom) == "1" })

	ctx := context.Background()
	if err := srv.SignalLock(ctx, lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("lock: %v", err)
	}
	if err := srv.SignalLock(ctx, lockRoom, false, time.UnixMilli(2000)); err != nil {
		t.Fatalf("unlock: %v", err)
	}

	a.insertText("2")
	waitFor(t, "the edit after unlocking", func() bool { return serverText(srv, lockRoom) == "12" })
}

func TestSignalLock_LeavesAnUnloadedRoomAlone(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	if err := srv.SignalLock(context.Background(), lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	if srv.WSProvider().GetDoc(lockRoom) != nil {
		t.Fatal("SignalLock loaded a room no instance holds")
	}
}

func TestSignalLock_ReachesARoomHeldOnlyByAnotherInstance(t *testing.T) {
	t.Parallel()

	relay := cluster.NewMemRelay()
	defer func() { _ = relay.Close() }()
	holder, other := New(testConfig()), New(testConfig())
	for _, s := range []*Server{holder, other} {
		if err := s.AttachRedisRelay(context.Background(), relay); err != nil {
			t.Fatalf("attach relay: %v", err)
		}
	}
	other.SetPresence(func(context.Context, string) (int, error) { return 1, nil })

	ts := httptest.NewServer(holder.Handler())
	defer ts.Close()
	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	a.insertText("1")
	waitFor(t, "the edit before the lock", func() bool { return serverText(holder, lockRoom) == "1" })

	if err := other.SignalLock(context.Background(), lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	waitFor(t, "the lock to reach the holding instance", func() bool {
		return holder.locks.locked(lockRoom, holder.WSProvider().GetDoc(lockRoom))
	})

	a.insertText("x")
	if code := a.closeCode(t); code != CloseProjectLocked {
		t.Fatalf("close code = %d, want %d", code, CloseProjectLocked)
	}
}

func TestSignalLock_ClosesARoomItLoadedForAnotherInstance(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	srv.SetPresence(func(context.Context, string) (int, error) { return 1, nil })
	if err := srv.SignalLock(context.Background(), lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	if srv.WSProvider().GetDoc(lockRoom) != nil {
		t.Fatal("the room loaded only to send the change is still open")
	}
	srv.locks.mu.Lock()
	tracked := len(srv.locks.rooms[lockRoom])
	srv.locks.mu.Unlock()
	if tracked != 0 {
		t.Fatalf("the closed room is still tracked (%d copies)", tracked)
	}
}

func TestSignalLock_SkipsARoomNoInstanceHolds(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	srv.SetPresence(func(context.Context, string) (int, error) { return 0, nil })
	if err := srv.SignalLock(context.Background(), lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	if srv.WSProvider().GetDoc(lockRoom) != nil {
		t.Fatal("SignalLock loaded a room no instance holds")
	}
}

func TestSignalLock_NewestChangeWinsAcrossInstances(t *testing.T) {
	t.Parallel()

	relay := cluster.NewMemRelay()
	defer func() { _ = relay.Close() }()
	x, y := New(testConfig()), New(testConfig())
	for _, s := range []*Server{x, y} {
		if err := s.AttachRedisRelay(context.Background(), relay); err != nil {
			t.Fatalf("attach relay: %v", err)
		}
		s.SetPresence(func(context.Context, string) (int, error) { return 2, nil })
	}
	for i, s := range []*Server{x, y} {
		ts := httptest.NewServer(s.Handler())
		defer ts.Close()
		c := dialE2E(t, ts, lockRoom, uint64(101+i))
		defer c.close()
		c.completeHandshake()
		// Locking before the server has read c's handshake would refuse it.
		edit := strconv.Itoa(i)
		c.insertText(edit)
		waitFor(t, "the edit before the lock", func() bool { return strings.Contains(serverText(s, lockRoom), edit) })
	}

	// Both instances write without waiting for each other, so the document may
	// keep either entry; every instance must still end on the newer change.
	ctx := context.Background()
	errs := make(chan error, 2)
	go func() { errs <- x.SignalLock(ctx, lockRoom, true, time.UnixMilli(2000)) }()
	go func() { errs <- y.SignalLock(ctx, lockRoom, false, time.UnixMilli(1000)) }()
	for range 2 {
		if err := <-errs; err != nil {
			t.Fatalf("SignalLock: %v", err)
		}
	}

	want := projectLock{Locked: true, At: 2000}
	for _, s := range []*Server{x, y} {
		waitFor(t, "the newer lock change", func() bool {
			got, ok := storedLock(s, lockRoom)
			return ok && got == want && s.locks.locked(lockRoom, s.WSProvider().GetDoc(lockRoom))
		})
	}
}

func TestSignalLock_WritesItsChangeAgainWhenAnOlderOneLandsBeforeItsObserver(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	// An older change another instance wrote concurrently lands between the
	// write and the lock observer, which then reads the older change.
	var older []byte
	var once sync.Once
	var lockedMeanwhile bool
	watch := srv.ws.OnLoadDocument
	srv.ws.OnLoadDocument = func(ctx context.Context, room string, doc *crdt.Doc) error {
		doc.GetMap(metadataMapName).Observe(func(ev crdt.YMapEvent) {
			if _, ok := ev.Keys[projectLockKey]; !ok || !ev.Txn.Local {
				return
			}
			once.Do(func() {
				if err := crdt.ApplyUpdateV1(doc, older, nil); err != nil {
					t.Errorf("apply the older change: %v", err)
				}
				lockedMeanwhile = srv.locks.locked(room, doc)
			})
		})
		return watch(ctx, room, doc)
	}
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()
	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	// Locking before the server has read a's handshake would refuse it.
	a.insertText("1")
	waitFor(t, "the edit before the lock", func() bool { return serverText(srv, lockRoom) == "1" })

	// Server client IDs are 32-bit, so this concurrent entry is the one the
	// document keeps.
	other := crdt.New(crdt.WithClientID(crdt.ClientID(math.MaxUint32 + 1)))
	if err := crdt.ApplyUpdateV1(other, crdt.EncodeStateAsUpdateV1(srv.WSProvider().GetDoc(lockRoom), nil), nil); err != nil {
		t.Fatal(err)
	}
	before := other.StateVector()
	m := other.GetMap(metadataMapName)
	other.Transact(func(txn *crdt.Transaction) {
		m.Set(txn, projectLockKey, lockEntry(srv, lockRoom, projectLock{Locked: false, At: 1000}))
	})
	older = crdt.EncodeStateAsUpdateV1(other, before)

	if err := srv.SignalLock(context.Background(), lockRoom, true, time.UnixMilli(2000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	if !lockedMeanwhile {
		t.Error("writes were let through while the lock was being written again")
	}
	want := projectLock{Locked: true, At: 2000}
	waitFor(t, "the newer lock change", func() bool {
		got, ok := storedLock(srv, lockRoom)
		return ok && got == want && srv.locks.locked(lockRoom, srv.WSProvider().GetDoc(lockRoom))
	})
}

func TestSignalLock_IgnoresAnEntryAPeerWrote(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()

	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	b := dialE2E(t, ts, lockRoom, 202)
	defer b.close()
	b.completeHandshake()

	// An entry far in the future would outrank every real change if trusted.
	a.setLockEntry(forgedLockEntry(9_000_000_000_000))
	a.insertText("a")
	waitFor(t, "the edit after the entry", func() bool { return serverText(srv, lockRoom) == "a" })
	if srv.locks.locked(lockRoom, srv.WSProvider().GetDoc(lockRoom)) {
		t.Fatal("a peer's entry locked the room")
	}
	b.insertText("b")
	waitFor(t, "another peer's edit", func() bool { return serverText(srv, lockRoom) == "ab" })

	ctx := context.Background()
	if err := srv.SignalLock(ctx, lockRoom, true, time.UnixMilli(1000)); err != nil {
		t.Fatalf("lock: %v", err)
	}
	if err := srv.SignalLock(ctx, lockRoom, false, time.UnixMilli(2000)); err != nil {
		t.Fatalf("unlock: %v", err)
	}
	if got, ok := storedLock(srv, lockRoom); !ok || got != (projectLock{Locked: false, At: 2000}) {
		t.Fatalf("stored lock = %+v, %v, want the unlock", got, ok)
	}
	if srv.locks.locked(lockRoom, srv.WSProvider().GetDoc(lockRoom)) {
		t.Fatal("the unlock did not take")
	}
}

// forgedLockEntry is a lock entry a peer could write: well formed, but not
// signed by the server.
func forgedLockEntry(at int64) map[string]any {
	return map[string]any{"locked": true, "at": float64(at), "sig": "forged"}
}

// deleteLockEntry removes the lock entry from c, as a client editing the
// document could.
func (c *e2eClient) deleteLockEntry() {
	m := c.doc.GetMap(metadataMapName)
	before := c.doc.StateVector()
	c.doc.Transact(func(txn *crdt.Transaction) {
		m.Delete(txn, projectLockKey)
	})
	c.writeSync(ygsync.EncodeUpdate(crdt.EncodeStateAsUpdateV1(c.doc, before)))
}

// syncUntil applies the server's sync frames to c's document until cond holds.
func (c *e2eClient) syncUntil(t *testing.T, what string, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(3 * time.Second)
	for !cond() {
		// A read that times out fails the connection, so wait out the deadline
		// in one read.
		mt, payload, err := c.readFrame(time.Until(deadline))
		if err != nil {
			t.Fatalf("waiting for %s: %v", what, err)
		}
		if mt != wireMsgSync {
			continue
		}
		if _, err := ygsync.ApplySyncMessage(c.doc, payload, nil); err != nil {
			t.Fatalf("apply a server sync message: %v", err)
		}
	}
}

// watchLockEntry records each lock entry c's document shows after a change to
// it, as the UI observes it to decide whether to fetch the project again. A
// removed entry is recorded as nil.
func (c *e2eClient) watchLockEntry() func() []any {
	m := c.doc.GetMap(metadataMapName)
	var mu sync.Mutex
	var seen []any
	m.Observe(func(ev crdt.YMapEvent) {
		if _, ok := ev.Keys[projectLockKey]; !ok {
			return
		}
		v, _ := m.Get(projectLockKey)
		mu.Lock()
		seen = append(seen, v)
		mu.Unlock()
	})
	return func() []any {
		mu.Lock()
		defer mu.Unlock()
		return append([]any(nil), seen...)
	}
}

func TestSignalLock_RemovesAnEntryAPeerWroteBeforeAnyChange(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()
	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	b := dialE2E(t, ts, lockRoom, 202)
	defer b.close()
	b.completeHandshake()
	// Until the server has answered b's handshake, the answer can carry the
	// room's state between a's entry and its repair. The server reads b's
	// frames in order, so once it has b's edit the answer is on its way, ahead
	// of a's edit after it.
	b.insertText("b")
	waitFor(t, "b's edit", func() bool { return serverText(srv, lockRoom) == "b" })
	a.insertText("0")
	b.syncUntil(t, "a's first edit", func() bool { return strings.Contains(b.doc.GetText("content").ToString(), "0") })
	seen := b.watchLockEntry()

	a.setLockEntry(forgedLockEntry(1000))
	a.insertText("a")
	b.syncUntil(t, "a's edit", func() bool { return strings.Contains(b.doc.GetText("content").ToString(), "a") })

	if v, ok := srv.WSProvider().GetDoc(lockRoom).GetMap(metadataMapName).Get(projectLockKey); ok {
		t.Fatalf("the room kept the peer's entry: %v", v)
	}
	if v, ok := b.doc.GetMap(metadataMapName).Get(projectLockKey); ok {
		t.Fatalf("another peer kept the peer's entry: %v", v)
	}
	if got := seen(); len(got) != 0 {
		t.Fatalf("another peer saw the entry change: %v", got)
	}
}

func TestSignalLock_PutsBackTheChangeAPeerOverwrote(t *testing.T) {
	t.Parallel()

	for name, clobber := range map[string]func(*e2eClient){
		"unsigned entry": func(c *e2eClient) { c.setLockEntry(forgedLockEntry(9_000_000_000_000)) },
		"removed entry":  func(c *e2eClient) { c.deleteLockEntry() },
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()

			srv := New(testConfig())
			ts := httptest.NewServer(srv.Handler())
			defer ts.Close()
			a := dialE2E(t, ts, lockRoom, 101)
			defer a.close()
			a.completeHandshake()
			b := dialE2E(t, ts, lockRoom, 202)
			defer b.close()
			b.completeHandshake()
			a.insertText("1")
			waitFor(t, "the edit before the change", func() bool { return serverText(srv, lockRoom) == "1" })

			// An unlock, so the room still takes a's writes.
			want := projectLock{Locked: false, At: 1000}
			if err := srv.SignalLock(context.Background(), lockRoom, want.Locked, time.UnixMilli(want.At)); err != nil {
				t.Fatalf("SignalLock: %v", err)
			}
			hasChange := func(c *e2eClient) func() bool {
				return func() bool {
					v, _ := c.doc.GetMap(metadataMapName).Get(projectLockKey)
					got, ok := srv.signedLock(lockRoom, v)
					return ok && got == want
				}
			}
			a.syncUntil(t, "the change at a", hasChange(a))
			b.syncUntil(t, "the change at b", hasChange(b))
			seen := b.watchLockEntry()

			clobber(a)
			a.insertText("2")
			b.syncUntil(t, "a's edit", func() bool { return b.doc.GetText("content").ToString() == "12" })

			if got, ok := storedLock(srv, lockRoom); !ok || got != want {
				t.Fatalf("stored lock = %+v, %v, want %+v", got, ok, want)
			}
			if !hasChange(b)() {
				t.Fatal("another peer did not keep the change")
			}
			for _, v := range seen() {
				if got, ok := srv.signedLock(lockRoom, v); !ok || got != want {
					t.Fatalf("another peer saw the entry change to %v", v)
				}
			}
			a.syncUntil(t, "the change back at the peer that overwrote it", hasChange(a))
		})
	}
}

func TestSignalLock_PutsBackTheChangeAPeerOnAnotherInstanceOverwrote(t *testing.T) {
	t.Parallel()

	relay := cluster.NewMemRelay()
	defer func() { _ = relay.Close() }()
	x, y := New(testConfig()), New(testConfig())
	for _, s := range []*Server{x, y} {
		if err := s.AttachRedisRelay(context.Background(), relay); err != nil {
			t.Fatalf("attach relay: %v", err)
		}
		s.SetPresence(func(context.Context, string) (int, error) { return 2, nil })
	}
	var clients []*e2eClient
	for i, s := range []*Server{x, y} {
		ts := httptest.NewServer(s.Handler())
		defer ts.Close()
		c := dialE2E(t, ts, lockRoom, uint64(101+i))
		defer c.close()
		c.completeHandshake()
		clients = append(clients, c)
	}
	clients[0].insertText("1")
	for _, s := range []*Server{x, y} {
		waitFor(t, "the edit before the change", func() bool { return serverText(s, lockRoom) == "1" })
	}

	want := projectLock{Locked: false, At: 1000}
	if err := x.SignalLock(context.Background(), lockRoom, want.Locked, time.UnixMilli(want.At)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	hasChange := func(c *e2eClient) func() bool {
		return func() bool {
			v, _ := c.doc.GetMap(metadataMapName).Get(projectLockKey)
			got, ok := x.signedLock(lockRoom, v)
			return ok && got == want
		}
	}
	// The peer must hold the change before overwriting it. An entry written
	// concurrently with the change can lose to it on its own, and then there
	// is nothing to repair.
	clients[0].syncUntil(t, "the change at the writer", hasChange(clients[0]))
	clients[1].syncUntil(t, "the change on the other instance", hasChange(clients[1]))

	clients[0].setLockEntry(forgedLockEntry(9_000_000_000_000))
	clients[0].insertText("2")
	for _, s := range []*Server{x, y} {
		waitFor(t, "the edit after the entry", func() bool { return serverText(s, lockRoom) == "12" })
		waitFor(t, "the change put back", func() bool {
			got, ok := storedLock(s, lockRoom)
			return ok && got == want
		})
	}
	clients[1].syncUntil(t, "the change put back on the other instance", func() bool {
		return hasChange(clients[1])() && clients[1].doc.GetText("content").ToString() == "12"
	})
}

// During a secret rotation two instances can hold a room with different
// secrets, so neither can verify the other's entry. Repairs must not chase
// each other: each instance writes the entry once, and edits that leave the
// entry alone do not touch it.
func TestSignalLock_InstancesWithDifferentSecretsDoNotFightOverTheEntry(t *testing.T) {
	t.Parallel()

	relay := cluster.NewMemRelay()
	defer func() { _ = relay.Close() }()
	cx, cy := testConfig(), testConfig()
	cx.APISecret, cy.APISecret = "secret-one", "secret-two"
	x, y := New(cx), New(cy)
	for _, s := range []*Server{x, y} {
		if err := s.AttachRedisRelay(context.Background(), relay); err != nil {
			t.Fatalf("attach relay: %v", err)
		}
		s.SetPresence(func(context.Context, string) (int, error) { return 2, nil })
	}
	var clients []*e2eClient
	for i, s := range []*Server{x, y} {
		ts := httptest.NewServer(s.Handler())
		defer ts.Close()
		c := dialE2E(t, ts, lockRoom, uint64(101+i))
		defer c.close()
		c.completeHandshake()
		clients = append(clients, c)
	}
	clients[0].insertText("1")
	for _, s := range []*Server{x, y} {
		waitFor(t, "the edit before the change", func() bool { return serverText(s, lockRoom) == "1" })
	}
	var mu sync.Mutex
	changes := map[*Server]int{}
	for _, s := range []*Server{x, y} {
		s.WSProvider().GetDoc(lockRoom).GetMap(metadataMapName).Observe(func(ev crdt.YMapEvent) {
			if _, ok := ev.Keys[projectLockKey]; ok {
				mu.Lock()
				changes[s]++
				mu.Unlock()
			}
		})
	}

	if err := x.SignalLock(context.Background(), lockRoom, false, time.UnixMilli(1000)); err != nil {
		t.Fatalf("SignalLock: %v", err)
	}
	clients[0].insertText("2")
	clients[1].insertText("3")
	for _, s := range []*Server{x, y} {
		waitFor(t, "the edits after the change", func() bool { return len(serverText(s, lockRoom)) == 3 })
	}
	time.Sleep(500 * time.Millisecond)

	mu.Lock()
	defer mu.Unlock()
	for _, s := range []*Server{x, y} {
		if changes[s] != 1 {
			t.Fatalf("instances saw %d and %d entry changes, want 1 each", changes[x], changes[y])
		}
	}
}

func TestSignalLock_RepairsALoadedUnsignedEntryOnTheNextPeerUpdate(t *testing.T) {
	t.Parallel()

	// The room was stored with an entry a peer wrote before entries were
	// repaired.
	ctx := context.Background()
	mem := persistence.NewMemoryPersistence()
	stored := crdt.New(crdt.WithClientID(crdt.ClientID(303)))
	m := stored.GetMap(metadataMapName)
	stored.Transact(func(txn *crdt.Transaction) {
		m.Set(txn, projectLockKey, forgedLockEntry(1000))
	})
	if _, err := mem.AppendUpdate(ctx, lockRoom, crdt.EncodeStateAsUpdateV1(stored, nil)); err != nil {
		t.Fatalf("AppendUpdate: %v", err)
	}
	cfg := testConfig()
	srv := NewWithPersistence(ctx, cfg, mem)
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()
	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	if _, ok := a.doc.GetMap(metadataMapName).Get(projectLockKey); !ok {
		t.Fatal("the room was not loaded with the stored entry")
	}

	a.insertText("a")
	waitFor(t, "the entry removed", func() bool {
		_, ok := srv.WSProvider().GetDoc(lockRoom).GetMap(metadataMapName).Get(projectLockKey)
		return !ok && serverText(srv, lockRoom) == "a"
	})
}

func TestSignalLock_PuttingBackTheLoadedChangeDoesNotEnforceIt(t *testing.T) {
	t.Parallel()

	for name, clobber := range map[string]func(*e2eClient){
		"unsigned entry": func(c *e2eClient) { c.setLockEntry(forgedLockEntry(9_000_000_000_000)) },
		"removed entry":  func(c *e2eClient) { c.deleteLockEntry() },
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()

			// The room was stored locked, and unlocked while no instance held
			// it, so the stored entry is out of date and a's connection may
			// write.
			ctx := context.Background()
			mem := persistence.NewMemoryPersistence()
			srv := NewWithPersistence(ctx, testConfig(), mem)
			loaded := projectLock{Locked: true, At: 1000}
			stored := crdt.New(crdt.WithClientID(crdt.ClientID(303)))
			m := stored.GetMap(metadataMapName)
			stored.Transact(func(txn *crdt.Transaction) {
				m.Set(txn, projectLockKey, lockEntry(srv, lockRoom, loaded))
			})
			if _, err := mem.AppendUpdate(ctx, lockRoom, crdt.EncodeStateAsUpdateV1(stored, nil)); err != nil {
				t.Fatalf("AppendUpdate: %v", err)
			}
			ts := httptest.NewServer(srv.Handler())
			defer ts.Close()
			a := dialE2E(t, ts, lockRoom, 101)
			defer a.close()
			a.completeHandshake()

			clobber(a)
			a.insertText("1")
			waitFor(t, "the edit after the entry", func() bool { return serverText(srv, lockRoom) == "1" })
			waitFor(t, "the loaded change put back", func() bool {
				got, ok := storedLock(srv, lockRoom)
				return ok && got == loaded
			})
			if srv.locks.locked(lockRoom, srv.WSProvider().GetDoc(lockRoom)) {
				t.Fatal("putting back the loaded change enforced it")
			}
			a.insertText("2")
			waitFor(t, "a later edit", func() bool { return serverText(srv, lockRoom) == "12" })
		})
	}
}

func TestProjectLocks_WarnUnsignedIsRateLimited(t *testing.T) {
	t.Parallel()

	l := newProjectLocks()
	rl := &roomLock{}
	t0 := time.Unix(1000, 0)
	if warn, n := l.warnUnsigned(rl, t0); !warn || n != 0 {
		t.Fatalf("first entry: warn = %v, suppressed = %d, want true, 0", warn, n)
	}
	for i := range 3 {
		if warn, _ := l.warnUnsigned(rl, t0.Add(time.Duration(i+1)*time.Second)); warn {
			t.Fatalf("entry %d within the interval was logged", i+2)
		}
	}
	if warn, n := l.warnUnsigned(rl, t0.Add(unsignedLockWarnEvery)); !warn || n != 3 {
		t.Fatalf("after the interval: warn = %v, suppressed = %d, want true, 3", warn, n)
	}
}

func TestSignalLock_APeerCannotBringBackAnOlderChange(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()

	holder := dialE2E(t, ts, lockRoom, 101)
	defer holder.close()
	holder.completeHandshake()
	holder.insertText("1")
	waitFor(t, "the edit before the lock", func() bool { return serverText(srv, lockRoom) == "1" })

	ctx := context.Background()
	lock := projectLock{Locked: true, At: 1000}
	if err := srv.SignalLock(ctx, lockRoom, lock.Locked, time.UnixMilli(lock.At)); err != nil {
		t.Fatalf("lock: %v", err)
	}
	if err := srv.SignalLock(ctx, lockRoom, false, time.UnixMilli(2000)); err != nil {
		t.Fatalf("unlock: %v", err)
	}

	// a joins after the unlock and writes back the lock's own signed entry.
	a := dialE2E(t, ts, lockRoom, 202)
	defer a.close()
	a.completeHandshake()
	a.setLockEntry(lockEntry(srv, lockRoom, lock))

	waitFor(t, "the unlock to be written again", func() bool {
		got, ok := storedLock(srv, lockRoom)
		return ok && got == (projectLock{Locked: false, At: 2000})
	})
	if srv.locks.locked(lockRoom, srv.WSProvider().GetDoc(lockRoom)) {
		t.Fatal("an older entry written back locked the room")
	}
}

func TestSignalLock_ARepeatedChangeIsWrittenOnce(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()
	a := dialE2E(t, ts, lockRoom, 101)
	defer a.close()
	a.completeHandshake()
	// Locking before the server has read a's handshake would refuse it.
	a.insertText("1")
	waitFor(t, "the edit before the lock", func() bool { return serverText(srv, lockRoom) == "1" })

	ctx := context.Background()
	at := time.UnixMilli(1000)
	if err := srv.SignalLock(ctx, lockRoom, true, at); err != nil {
		t.Fatalf("lock: %v", err)
	}
	doc := srv.WSProvider().GetDoc(lockRoom)
	before := doc.StateVector()
	if err := srv.SignalLock(ctx, lockRoom, true, at); err != nil {
		t.Fatalf("repeated lock: %v", err)
	}
	if after := doc.StateVector(); after[doc.ClientID()] != before[doc.ClientID()] {
		t.Fatalf("the repeated change was written again: clock %d -> %d", before[doc.ClientID()], after[doc.ClientID()])
	}
}

func TestWatchProjectLock_DoesNotEnforceTheLoadedValue(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	doc := crdt.New()
	m := doc.GetMap(metadataMapName)
	doc.Transact(func(txn *crdt.Transaction) {
		m.Set(txn, projectLockKey, lockEntry(srv, lockRoom, projectLock{Locked: true, At: 1000}))
	})

	if err := srv.watchProjectLock(context.Background(), lockRoom, doc); err != nil {
		t.Fatalf("watchProjectLock: %v", err)
	}
	if srv.locks.locked(lockRoom, doc) {
		t.Fatal("a lock value loaded from storage refused writes")
	}

	doc.Transact(func(txn *crdt.Transaction) {
		m.Set(txn, projectLockKey, lockEntry(srv, lockRoom, projectLock{Locked: true, At: 2000}))
	})
	if !srv.locks.locked(lockRoom, doc) {
		t.Fatal("a lock change on a loaded document did not refuse writes")
	}
}

func TestLockSignature_IsBoundToTheRoom(t *testing.T) {
	t.Parallel()

	srv := New(testConfig())
	l := projectLock{Locked: true, At: 1000}
	if _, ok := srv.signedLock(lockRoom, lockEntry(srv, lockRoom, l)); !ok {
		t.Fatal("the server's own entry did not verify")
	}
	if _, ok := srv.signedLock("other-room", lockEntry(srv, lockRoom, l)); ok {
		t.Fatal("an entry copied from another project verified")
	}
	other := testConfig()
	other.APISecret = "another secret"
	if _, ok := New(other).signedLock(lockRoom, lockEntry(srv, lockRoom, l)); ok {
		t.Fatal("an entry signed with another secret verified")
	}
}

func TestProjectLocks_UnloadKeepsTheReloadedCopy(t *testing.T) {
	t.Parallel()

	l := newProjectLocks()
	oldDoc, newDoc := crdt.New(), crdt.New()
	l.add(lockRoom, &roomLock{doc: oldDoc, latest: projectLock{Locked: true, At: 1}, enforced: true})
	l.add(lockRoom, &roomLock{doc: newDoc, latest: projectLock{Locked: true, At: 1}, enforced: true})

	l.remove(lockRoom)
	if l.locked(lockRoom, oldDoc) {
		t.Fatal("the unloaded copy is still tracked")
	}
	if !l.locked(lockRoom, newDoc) {
		t.Fatal("unloading the old copy dropped the reloaded one")
	}

	l.remove(lockRoom)
	if _, ok := l.rooms[lockRoom]; ok {
		t.Fatal("the room is still tracked after its last copy unloaded")
	}
}

func TestDecodeProjectLock(t *testing.T) {
	t.Parallel()

	got, sig, ok := decodeProjectLock(map[string]any{"locked": true, "at": float64(1_700_000_000_123), "sig": "s"})
	if !ok || got != (projectLock{Locked: true, At: 1_700_000_000_123}) || sig != "s" {
		t.Fatalf("decode = %+v, %q, %v", got, sig, ok)
	}
	got, _, ok = decodeProjectLock(map[string]any{"locked": false, "at": int64(5), "sig": "s"})
	if !ok || got != (projectLock{Locked: false, At: 5}) {
		t.Fatalf("decode int64 = %+v, %v", got, ok)
	}
	if _, _, ok := decodeProjectLock(true); ok {
		t.Fatal("a bare bool decoded as a lock entry")
	}
	if _, _, ok := decodeProjectLock(map[string]any{"at": float64(1), "sig": "s"}); ok {
		t.Fatal("an entry without locked decoded")
	}
	if _, _, ok := decodeProjectLock(map[string]any{"locked": true, "at": float64(1)}); ok {
		t.Fatal("an entry without a signature decoded")
	}
}
