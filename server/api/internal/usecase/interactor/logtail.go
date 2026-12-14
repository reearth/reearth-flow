package interactor

import (
	"context"
	"sync"
	"time"

	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	reearth_log "github.com/reearth/reearthx/log"
)

const (
	defaultLogTailInterval = 15 * time.Second
	// defaultLogTailDrain outlasts the Postgres reader's 5s hold-back, so rows committed before a job
	// ended are still delivered.
	defaultLogTailDrain = 10 * time.Second
)

type logTailReader[T any] func(ctx context.Context, jobID id.JobID, cursor string) ([]T, string, error)

// logTail streams a job's live-store entries to subscribers from one watcher per job.
// Delivery is at least once: an entry can repeat when a subscriber joins a running watcher or Pub/Sub redelivers it.
type logTail[T any] struct {
	read     logTailReader[T]
	jobRepo  repo.Job
	broker   *subscription.Broker[T]
	watchers map[string]struct{}
	name     string
	interval time.Duration
	drain    time.Duration
	mu       sync.Mutex
}

func newLogTail[T any](name string, jobRepo repo.Job, broker *subscription.Broker[T], read logTailReader[T]) *logTail[T] {
	return &logTail[T]{
		name:     name,
		jobRepo:  jobRepo,
		broker:   broker,
		read:     read,
		watchers: make(map[string]struct{}),
		interval: defaultLogTailInterval,
		drain:    defaultLogTailDrain,
	}
}

// ctx bounds only the catch-up read, not the subscription.
func (t *logTail[T]) subscribe(ctx context.Context, jobID id.JobID) chan T {
	key := jobID.String()

	t.mu.Lock()
	defer t.mu.Unlock()

	ch := t.broker.Subscribe(key)
	if _, running := t.watchers[key]; running {
		go t.catchUp(ctx, jobID, ch)
		return ch
	}
	t.watchers[key] = struct{}{}
	go t.watch(jobID)
	return ch
}

func (t *logTail[T]) unsubscribe(jobID id.JobID, ch chan T) {
	t.broker.Unsubscribe(jobID.String(), ch)
}

func (t *logTail[T]) catchUp(ctx context.Context, jobID id.JobID, ch chan T) {
	for {
		items, _, err := t.read(ctx, jobID, "")
		if err == nil {
			t.broker.Deliver(jobID.String(), ch, items)
			return
		}
		reearth_log.Warnfc(ctx, "%s: failed to read earlier entries for a new subscriber, retrying: %v", t.name, err)
		select {
		case <-time.After(t.interval):
		case <-ctx.Done():
			return
		}
	}
}

// watch stops when the job has no subscribers, or at the first successful read drain after the job was seen terminal.
// Its first successful read is the backlog for the subscribers present then.
func (t *logTail[T]) watch(jobID id.JobID) {
	ctx := context.Background()
	key := jobID.String()
	cursor := ""
	first := true
	var terminalAt time.Time

	ticker := time.NewTicker(t.interval)
	defer ticker.Stop()

	for {
		if t.stopIfIdle(key) {
			return
		}

		if terminalAt.IsZero() {
			if j, err := t.jobRepo.FindByID(ctx, jobID); err != nil {
				reearth_log.Warnfc(ctx, "%s: failed to get job status: %v", t.name, err)
			} else if j != nil {
				s := j.Status()
				if s == job.StatusCompleted || s == job.StatusFailed || s == job.StatusCancelled {
					terminalAt = time.Now()
				}
			}
		}

		items, next, err := t.read(ctx, jobID, cursor)
		if err != nil {
			reearth_log.Warnfc(ctx, "%s: failed to read new entries: %v", t.name, err)
		} else {
			if first {
				for _, ch := range t.broker.Channels(key) {
					t.broker.Deliver(key, ch, items)
				}
				first = false
			} else {
				t.broker.Notify(key, items)
			}
			cursor = next
			if !terminalAt.IsZero() && time.Since(terminalAt) >= t.drain {
				t.stop(key)
				return
			}
		}

		<-ticker.C
	}
}

// stopIfIdle holds mu so a subscriber cannot join between the check and the removal.
func (t *logTail[T]) stopIfIdle(key string) bool {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.broker.CountSubscribers(key) > 0 {
		return false
	}
	delete(t.watchers, key)
	return true
}

func (t *logTail[T]) stop(key string) {
	t.mu.Lock()
	defer t.mu.Unlock()
	delete(t.watchers, key)
}
