package subscription

import (
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestBroker_SlowSubscriberReceivesEveryItemInOrder(t *testing.T) {
	b := NewBroker[int](DefaultMaxQueue)
	ch := b.Subscribe("job")

	const n = 10_000
	items := make([]int, n)
	for i := range items {
		items[i] = i
	}
	done := make(chan struct{})
	go func() {
		b.Notify("job", items[:n/2])
		b.Notify("job", items[n/2:])
		close(done)
	}()
	select {
	case <-done:
	case <-time.After(time.Second):
		t.Fatal("Notify blocked on a slow subscriber")
	}

	for i := range n {
		select {
		case got := <-ch:
			require.Equal(t, i, got)
		case <-time.After(time.Second):
			t.Fatalf("item %d never arrived", i)
		}
	}
}

func TestBroker_OverflowClosesSubscriber(t *testing.T) {
	b := NewBroker[int](3)
	ch := b.Subscribe("job")

	b.Notify("job", []int{1, 2, 3, 4})
	assert.Equal(t, 0, b.CountSubscribers("job"))
	select {
	case _, ok := <-ch:
		assert.False(t, ok)
	case <-time.After(time.Second):
		t.Fatal("overflowed subscriber was not closed")
	}
}

func recv[T any](t *testing.T, name string, ch chan T, want T) {
	t.Helper()
	select {
	case got, ok := <-ch:
		require.True(t, ok, "%s closed while waiting for %v", name, want)
		assert.Equal(t, want, got, name)
	case <-time.After(time.Second):
		t.Fatalf("%s: timed out waiting for %v", name, want)
	}
}

func TestBroker_DeliverReachesOnlyItsSubscriber(t *testing.T) {
	b := NewBroker[string](DefaultMaxQueue)
	a := b.Subscribe("job")
	other := b.Subscribe("job")

	require.True(t, b.Deliver("job", a, []string{"backfill"}))
	b.Notify("job", []string{"live"})

	recv(t, "a", a, "backfill")
	recv(t, "a", a, "live")
	recv(t, "other", other, "live")
}

func TestBroker_DeliverWaitsForRoomInsteadOfOverflowing(t *testing.T) {
	b := NewBroker[int](4)
	ch := b.Subscribe("job")

	items := make([]int, 20)
	for i := range items {
		items[i] = i
	}
	delivered := make(chan bool, 1)
	go func() { delivered <- b.Deliver("job", ch, items) }()

	for i := range items {
		recv(t, "ch", ch, i)
	}
	require.True(t, <-delivered)
	assert.Equal(t, 1, b.CountSubscribers("job"))
}

func TestBroker_DeliverStopsWhenSubscriberLeaves(t *testing.T) {
	b := NewBroker[int](2)
	ch := b.Subscribe("job")

	delivered := make(chan bool, 1)
	go func() { delivered <- b.Deliver("job", ch, make([]int, 10)) }()
	time.Sleep(20 * time.Millisecond)
	b.Unsubscribe("job", ch)

	select {
	case ok := <-delivered:
		assert.False(t, ok)
	case <-time.After(time.Second):
		t.Fatal("Deliver kept waiting after the subscriber left")
	}
}

func TestBroker_UnsubscribeClosesChannel(t *testing.T) {
	b := NewBroker[int](DefaultMaxQueue)
	ch := b.Subscribe("job")
	b.Notify("job", []int{1})

	b.Unsubscribe("job", ch)
	b.Unsubscribe("job", ch)
	b.Notify("job", []int{2})

	assert.Equal(t, 0, b.CountSubscribers("job"))
	assert.Eventually(t, func() bool {
		for {
			select {
			case _, ok := <-ch:
				if !ok {
					return true
				}
			default:
				return false
			}
		}
	}, time.Second, time.Millisecond)
}
