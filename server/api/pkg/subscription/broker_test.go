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

func TestBroker_SendReachesOnlyItsSubscriber(t *testing.T) {
	b := NewBroker[string](DefaultMaxQueue)
	a := b.Subscribe("job")
	other := b.Subscribe("job")

	b.Send("job", a, []string{"backfill"})
	b.Notify("job", []string{"live"})

	assert.Equal(t, "backfill", <-a)
	assert.Equal(t, "live", <-a)
	assert.Equal(t, "live", <-other)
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
