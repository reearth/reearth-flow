package interactor

import (
	"context"
	"errors"
	"strconv"
	"sync"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type fakeLiveStream struct {
	entries  []string
	failNext int
	mu       sync.Mutex
}

func (f *fakeLiveStream) add(e ...string) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.entries = append(f.entries, e...)
}

func (f *fakeLiveStream) failReads(n int) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.failNext = n
}

func (f *fakeLiveStream) read(_ context.Context, _ id.JobID, cursor string) ([]string, string, error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.failNext > 0 {
		f.failNext--
		return nil, "", errors.New("store unavailable")
	}
	n := 0
	if cursor != "" {
		n, _ = strconv.Atoi(cursor)
	}
	out := append([]string(nil), f.entries[n:]...)
	return out, strconv.Itoa(len(f.entries)), nil
}

func newTestTail(t *testing.T, status job.Status) (*logTail[string], *fakeLiveStream, id.JobID) {
	t.Helper()
	j := job.New().NewID().Deployment(id.NewDeploymentID().Ref()).
		Workspace(accountsid.NewWorkspaceID()).Status(status).StartedAt(time.Now()).MustBuild()
	store := &fakeLiveStream{}
	tail := newLogTail("test", &mockJobRepo{job: j}, subscription.NewBroker[string](subscription.DefaultMaxQueue), store.read)
	tail.interval = 5 * time.Millisecond
	tail.drain = 50 * time.Millisecond
	return tail, store, j.ID()
}

func receive(t *testing.T, ch chan string, want ...string) {
	t.Helper()
	var got []string
	deadline := time.After(2 * time.Second)
	for len(got) < len(want) {
		select {
		case e, ok := <-ch:
			require.True(t, ok, "channel closed after %v", got)
			got = append(got, e)
		case <-deadline:
			t.Fatalf("got %v, want %v", got, want)
		}
	}
	assert.Equal(t, want, got)
}

func watcherCount(tail *logTail[string]) int {
	tail.mu.Lock()
	defer tail.mu.Unlock()
	return len(tail.watchers)
}

func TestLogTail_DeliversEntriesStoredLate(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusRunning)
	store.add("first")

	ch := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, ch)
	receive(t, ch, "first")

	store.add("stamped an hour ago, stored now")
	receive(t, ch, "stamped an hour ago, stored now")
}

func TestLogTail_LateJoinerGetsEarlierEntries(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusRunning)
	store.add("a", "b")

	first := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, first)
	receive(t, first, "a", "b")

	second := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, second)
	receive(t, second, "a", "b")
	assert.Equal(t, 1, watcherCount(tail))
}

func TestLogTail_TerminalJobDrainsThenStops(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusCompleted)
	store.add("last line")

	ch := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, ch)
	receive(t, ch, "last line")

	// Committed before the job ended but readable only after it.
	store.add("settled after the end")
	receive(t, ch, "settled after the end")
	assert.Eventually(t, func() bool { return watcherCount(tail) == 0 }, 2*time.Second, time.Millisecond)
}

func TestLogTail_CatchUpRetriesAfterReadError(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusRunning)
	store.add("a")

	first := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, first)
	receive(t, first, "a")

	store.failReads(2)
	second := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, second)
	receive(t, second, "a")
}

func TestLogTail_BacklogLargerThanQueueIsDelivered(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusRunning)
	tail.broker = subscription.NewBroker[string](10)
	want := make([]string, 25)
	for i := range want {
		want[i] = strconv.Itoa(i)
	}
	store.add(want...)

	first := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, first)
	receive(t, first, want...)

	second := tail.subscribe(context.Background(), jobID)
	defer tail.unsubscribe(jobID, second)
	receive(t, second, want...)
}

func TestLogTail_ResubscribeChurnKeepsDelivering(t *testing.T) {
	tail, store, jobID := newTestTail(t, job.StatusRunning)
	tail.interval = time.Millisecond

	for i := range 200 {
		ch := tail.subscribe(context.Background(), jobID)
		entry := "entry " + strconv.Itoa(i)
		store.add(entry)

		deadline := time.After(2 * time.Second)
	wait:
		for {
			select {
			case e := <-ch:
				if e == entry {
					break wait
				}
			case <-deadline:
				t.Fatalf("iteration %d: %q was never delivered", i, entry)
			}
		}
		tail.unsubscribe(jobID, ch)
	}
}

func TestLogTail_IdleWatcherStops(t *testing.T) {
	tail, _, jobID := newTestTail(t, job.StatusRunning)

	ch := tail.subscribe(context.Background(), jobID)
	assert.Equal(t, 1, watcherCount(tail))
	tail.unsubscribe(jobID, ch)
	assert.Eventually(t, func() bool { return watcherCount(tail) == 0 }, 2*time.Second, time.Millisecond)
}
