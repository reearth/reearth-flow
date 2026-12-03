package subscription

import "sync"

const DefaultMaxQueue = 100_000

// Broker fans items out to subscribers by key, each with its own queue so a slow reader delays only itself.
// A subscriber more than maxQueue items behind is closed rather than dropping items.
type Broker[T any] struct {
	subs     map[string]map[chan T]*subscriber[T]
	maxQueue int
	mu       sync.Mutex
}

func NewBroker[T any](maxQueue int) *Broker[T] {
	return &Broker[T]{
		subs:     make(map[string]map[chan T]*subscriber[T]),
		maxQueue: maxQueue,
	}
}

func (b *Broker[T]) Subscribe(key string) chan T {
	s := &subscriber[T]{
		out:  make(chan T),
		wake: make(chan struct{}, 1),
		done: make(chan struct{}),
	}
	go s.pump()

	b.mu.Lock()
	defer b.mu.Unlock()
	if b.subs[key] == nil {
		b.subs[key] = make(map[chan T]*subscriber[T])
	}
	b.subs[key][s.out] = s
	return s.out
}

// Unsubscribe discards ch's undelivered items and closes it.
func (b *Broker[T]) Unsubscribe(key string, ch chan T) {
	b.mu.Lock()
	defer b.mu.Unlock()
	if s, ok := b.subs[key][ch]; ok {
		b.removeLocked(key, ch, s)
	}
}

func (b *Broker[T]) Notify(key string, items []T) {
	if len(items) == 0 {
		return
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	for ch, s := range b.subs[key] {
		if !s.push(items, b.maxQueue) {
			b.removeLocked(key, ch, s)
		}
	}
}

func (b *Broker[T]) Send(key string, ch chan T, items []T) {
	if len(items) == 0 {
		return
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	if s, ok := b.subs[key][ch]; ok && !s.push(items, b.maxQueue) {
		b.removeLocked(key, ch, s)
	}
}

func (b *Broker[T]) CountSubscribers(key string) int {
	b.mu.Lock()
	defer b.mu.Unlock()
	return len(b.subs[key])
}

func (b *Broker[T]) removeLocked(key string, ch chan T, s *subscriber[T]) {
	close(s.done)
	delete(b.subs[key], ch)
	if len(b.subs[key]) == 0 {
		delete(b.subs, key)
	}
}

type subscriber[T any] struct {
	out   chan T
	wake  chan struct{}
	done  chan struct{}
	queue []T
	mu    sync.Mutex
}

// push reports false, queuing nothing, when items would take the queue past maxQueue.
func (s *subscriber[T]) push(items []T, maxQueue int) bool {
	s.mu.Lock()
	if len(s.queue)+len(items) > maxQueue {
		s.mu.Unlock()
		return false
	}
	s.queue = append(s.queue, items...)
	s.mu.Unlock()

	select {
	case s.wake <- struct{}{}:
	default:
	}
	return true
}

func (s *subscriber[T]) pump() {
	defer close(s.out)
	for {
		s.mu.Lock()
		if len(s.queue) == 0 {
			s.queue = nil
			s.mu.Unlock()
			select {
			case <-s.wake:
				continue
			case <-s.done:
				return
			}
		}
		item := s.queue[0]
		var zero T
		s.queue[0] = zero
		s.queue = s.queue[1:]
		s.mu.Unlock()

		select {
		case s.out <- item:
		case <-s.done:
			return
		}
	}
}
