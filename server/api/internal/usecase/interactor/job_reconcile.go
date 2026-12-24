package interactor

import (
	"context"
	"errors"
	"fmt"
	"runtime/debug"
	"strings"
	"time"
	"unicode/utf8"

	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/notification"
	"github.com/reearth/reearthx/log"
)

// Reconcile syncs a job with Batch and its completion event and finalizes it once, from any instance.
func (i *Job) Reconcile(ctx context.Context, jobID id.JobID) (*job.Job, error) {
	lock := i.getJobLock(jobID.String())
	lock.Lock()
	defer lock.Unlock()

	return i.reconcileLocked(ctx, jobID, nil)
}

// ReconcileEvent is Reconcile that uses event when the live store does not hold the job's completion event yet.
func (i *Job) ReconcileEvent(ctx context.Context, event *gateway.JobCompleteEvent) (*job.Job, error) {
	jobID, err := id.JobIDFrom(event.JobID)
	if err != nil {
		return nil, err
	}
	lock := i.getJobLock(jobID.String())
	lock.Lock()
	defer lock.Unlock()

	return i.reconcileLocked(ctx, jobID, event)
}

const (
	// reconcileDueWindow is how far back ReconcileDue looks for jobs by start time.
	reconcileDueWindow = 7 * 24 * time.Hour
	// reconcileDueLimit caps the jobs one ReconcileDue call reconciles.
	reconcileDueLimit = 200
	// reconcileDueBudget is how long ReconcileDue keeps starting jobs; it stays under the scheduler's 3-minute attempt deadline.
	reconcileDueBudget = 2 * time.Minute
)

// ReconcileDue reconciles the jobs nothing else may be watching, least recently swept first, until its budget runs out.
func (i *Job) ReconcileDue(ctx context.Context) (interfaces.ReconcileDueResult, error) {
	var res interfaces.ReconcileDueResult
	if err := ctx.Err(); err != nil {
		return res, err
	}
	start := i.clock()
	ids, err := i.jobRepo.FindIDsToReconcile(ctx, start.Add(-reconcileDueWindow), start, reconcileDueLimit)
	if err != nil {
		return res, err
	}
	for n, jid := range ids {
		if err := ctx.Err(); err != nil {
			return res, err
		}
		if i.clock().Sub(start) >= reconcileDueBudget {
			res.Deferred = len(ids) - n
			break
		}
		res.Checked++
		j, err := i.reconcileRecovering(ctx, jid)
		if markErr := i.jobRepo.MarkSwept(ctx, jid, i.clock()); markErr != nil {
			log.Warnfc(ctx, "job: failed to record the sweep of job %s: %v", jid, markErr)
		}
		if err != nil {
			res.Errors++
			log.Errorfc(ctx, "job: failed to reconcile due job %s: %v", jid, err)
			continue
		}
		if !j.Status().IsTerminal() {
			res.Unfinished++
		}
	}
	return res, ctx.Err()
}

// reconcileRecovering is Reconcile that turns a panic into an error, so one job cannot stop the sweep.
func (i *Job) reconcileRecovering(ctx context.Context, jid id.JobID) (j *job.Job, err error) {
	defer func() {
		if r := recover(); r != nil {
			j, err = nil, fmt.Errorf("panic: %v\n%s", r, debug.Stack())
		}
	}()
	return i.Reconcile(ctx, jid)
}

// reconcileLocked is Reconcile for a caller that holds the job's lock; pushed stands in for a completion event the store lacks.
func (i *Job) reconcileLocked(ctx context.Context, jobID id.JobID, pushed *gateway.JobCompleteEvent) (*job.Job, error) {
	j, err := i.jobRepo.FindByID(ctx, jobID)
	if err != nil {
		return nil, err
	}
	if j.Status().IsTerminal() {
		// Another call, possibly on another instance, finished it.
		diagErr := i.catchUpFinished(ctx, j, pushed)
		i.subscriptions.Notify(jobID.String(), j.Status())
		if pushed != nil && diagErr != nil {
			return j, diagErr
		}
		return j, nil
	}

	changed := false

	// Cloud Run debug jobs have no Batch job to ask.
	if j.GCPJobID() != "" && i.batch != nil {
		s, err := i.batch.GetJobStatus(ctx, j.GCPJobID())
		if err != nil {
			return nil, err
		}
		if bs := job.Status(s); j.BatchStatus() == nil || *j.BatchStatus() != bs {
			j.SetBatchStatus(bs)
			changed = true
		}
	}

	var event *gateway.JobCompleteEvent
	var eventErr error
	if i.redis != nil {
		event, eventErr = i.redis.GetJobCompleteEvent(ctx, jobID)
		if eventErr != nil {
			log.Warnfc(ctx, "job: failed to get the completion event for job %s: %v", jobID, eventErr)
		}
	}
	if event == nil && pushed != nil {
		event, eventErr = pushed, nil
	}
	if ws := workerStatusOf(event); ws != "" && (j.WorkerStatus() == nil || *j.WorkerStatus() != ws) {
		j.SetWorkerStatus(ws)
		changed = true
	}

	if j.Status().IsTerminal() {
		got, _, err := i.finalize(ctx, j, event)
		if errors.Is(err, errTerminalDiagnostics) && pushed == nil {
			// The event stays in the store, so a later reconcile retries its diagnostics.
			return got, nil
		}
		return got, err
	}
	// A Cloud Run job with no result runs from its first log, and fails if nothing dispatches it or no result can still arrive.
	if event == nil && eventErr == nil && !changed && i.redis != nil {
		moved, err := i.startRunningOnFirstLog(ctx, j)
		if err != nil {
			return nil, err
		}
		if !moved {
			if moved, err = i.failAbandonedDispatch(ctx, j); err != nil {
				return nil, err
			}
		}
		if !moved {
			if moved, err = i.failOverdueCloudRun(ctx, j); err != nil {
				return nil, err
			}
		}
		if moved {
			return i.jobRepo.FindByID(ctx, jobID)
		}
	}
	if !changed {
		return j, nil
	}

	// Still running: keep the event for its finish time and diagnostics.
	j.SetStatus(j.Status())
	saved, err := i.jobRepo.SaveIfNotTerminal(ctx, j)
	if err != nil {
		return nil, err
	}
	if !saved {
		return i.reloadFinished(ctx, jobID)
	}
	i.subscriptions.Notify(jobID.String(), j.Status())
	return j, nil
}

// errTerminalDiagnostics wraps a failure to save a completion event's diagnostics after the job itself was saved.
var errTerminalDiagnostics = errors.New("failed to persist terminal diagnostics")

// finalize saves terminal j unless already finished elsewhere; only the winner runs side effects.
// A diagnostics failure is returned as errTerminalDiagnostics alongside the saved job.
func (i *Job) finalize(ctx context.Context, j *job.Job, event *gateway.JobCompleteEvent) (*job.Job, bool, error) {
	if j.CompletedAt() == nil {
		finishedAt := time.Now()
		if event != nil && !event.Timestamp.IsZero() {
			finishedAt = event.Timestamp
		}
		j.SetCompletedAt(&finishedAt)
	}
	j.SetStatus(j.Status())
	if j.Status() == job.StatusFailed && j.FailureReason() == nil {
		reason := failureReasonOf(event)
		j.SetFailureReason(&reason)
	}

	// Before the event is deleted, or a failure loses diagnostics; writes are idempotent.
	var diagErr error
	if event != nil {
		if err := i.persistTerminalDiagnostics(ctx, j.ID(), event); err != nil {
			diagErr = fmt.Errorf("%w for job %s: %v", errTerminalDiagnostics, j.ID(), err)
			log.Warnfc(ctx, "job: %v", diagErr)
		}
	}

	if err := i.updateJobArtifacts(ctx, j); err != nil {
		log.Errorfc(ctx, "job: failed to update artifacts for job %s: %v", j.ID(), err)
	}

	saved, err := i.jobRepo.SaveIfNotTerminal(ctx, j)
	if err != nil {
		return nil, false, err
	}
	if !saved {
		got, err := i.reloadFinished(ctx, j.ID())
		return got, false, err
	}

	if event != nil && diagErr == nil && i.redis != nil {
		if err := i.redis.DeleteJobCompleteEvent(ctx, j.ID()); err != nil {
			log.Warnfc(ctx, "job: failed to delete the completion event for job %s: %v", j.ID(), err)
		}
	}
	logJobFinished(ctx, j)
	i.deliverNotification(ctx, j)
	i.subscriptions.Notify(j.ID().String(), j.Status())
	return j, true, diagErr
}

// catchUpFinished retries what finishing a job left undone: diagnostics, artifact listing and the webhook.
// Diagnostics come from the stored completion event, or from pushed when the store has none; their failure is returned.
func (i *Job) catchUpFinished(ctx context.Context, j *job.Job, pushed *gateway.JobCompleteEvent) error {
	var stored *gateway.JobCompleteEvent
	if i.redis != nil {
		var err error
		if stored, err = i.redis.GetJobCompleteEvent(ctx, j.ID()); err != nil {
			log.Warnfc(ctx, "job: failed to get the completion event for finished job %s: %v", j.ID(), err)
		}
	}
	event := stored
	if event == nil {
		event = pushed
	}
	var diagErr error
	if event != nil {
		if err := i.persistTerminalDiagnostics(ctx, j.ID(), event); err != nil {
			diagErr = fmt.Errorf("%w for job %s: %v", errTerminalDiagnostics, j.ID(), err)
			log.Warnfc(ctx, "job: %v", diagErr)
		} else if stored != nil {
			if err := i.redis.DeleteJobCompleteEvent(ctx, j.ID()); err != nil {
				log.Warnfc(ctx, "job: failed to delete the completion event for job %s: %v", j.ID(), err)
			}
		}
	}

	if j.ArtifactsPending() {
		if err := i.updateJobArtifacts(ctx, j); err != nil {
			log.Errorfc(ctx, "job: failed to update artifacts for job %s: %v", j.ID(), err)
		} else if err := i.jobRepo.Save(ctx, j); err != nil {
			log.Errorfc(ctx, "job: failed to save artifacts for job %s: %v", j.ID(), err)
		}
	}

	i.deliverNotification(ctx, j)
	return diagErr
}

// reloadFinished returns the job another writer finished and notifies subscribers.
func (i *Job) reloadFinished(ctx context.Context, jobID id.JobID) (*job.Job, error) {
	j, err := i.jobRepo.FindByID(ctx, jobID)
	if err != nil {
		return nil, err
	}
	i.subscriptions.Notify(jobID.String(), j.Status())
	return j, nil
}

const (
	// notificationPreflightTimeout bounds the log-existence checks before a webhook is sent.
	notificationPreflightTimeout = 20 * time.Second
	// notificationClaimLease outlasts the preflight checks plus the notifier's own timeout.
	notificationClaimLease = notificationPreflightTimeout + notification.SendTimeout + 10*time.Second
	// notificationRetryMaxDelay caps how long a failed webhook waits before its next attempt.
	notificationRetryMaxDelay = 12 * time.Hour
)

// deliverNotification sends an unsent webhook once outputs are listed; a claim keeps instances from sending it twice.
func (i *Job) deliverNotification(ctx context.Context, j *job.Job) {
	url := j.NotificationURL()
	if url == nil || j.NotifiedAt() != nil || j.ArtifactsPending() {
		return
	}
	now := i.clock()
	claimed, err := i.jobRepo.ClaimNotification(ctx, j.ID(), now, now.Add(notificationClaimLease))
	if err != nil {
		log.Errorfc(ctx, "job: failed to claim the completion webhook for job %s: %v", j.ID(), err)
		return
	}
	if !claimed {
		return
	}
	preflightCtx, cancel := context.WithTimeout(ctx, notificationPreflightTimeout)
	defer cancel()
	if err := i.sendCompletionNotification(preflightCtx, j, *url); err != nil {
		retryAt := now.Add(notificationRetryDelay(j, now))
		log.Errorfc(ctx, "job: failed to send the completion webhook for job %s, retrying after %s: %v", j.ID(), retryAt.Format(time.RFC3339), err)
		if err := i.jobRepo.DeferNotification(ctx, j.ID(), retryAt); err != nil {
			log.Errorfc(ctx, "job: failed to hold the completion webhook of job %s for a retry: %v", j.ID(), err)
		}
		return
	}
	sentAt := time.Now()
	j.SetNotifiedAt(&sentAt)
	if err := i.jobRepo.MarkNotified(ctx, j.ID(), sentAt); err != nil {
		log.Errorfc(ctx, "job: sent the completion webhook for job %s but could not record it: %v", j.ID(), err)
	}
}

// notificationRetryDelay waits as long as the job has been finished, from one claim lease up to notificationRetryMaxDelay.
func notificationRetryDelay(j *job.Job, now time.Time) time.Duration {
	delay := notificationClaimLease
	if c := j.CompletedAt(); c != nil {
		delay = max(delay, now.Sub(*c))
	}
	return min(delay, notificationRetryMaxDelay)
}

const (
	// failureReasonStopped is the failure reason when the engine reported no failed node.
	failureReasonStopped = "The run stopped before the workflow finished."
	// failureReasonNotStarted is the failure reason when Batch made no job for the run.
	failureReasonNotStarted = "The run could not be started."
	// failureReasonSubmitUnknown is the failure reason when Batch's answer to the submission was lost.
	failureReasonSubmitUnknown = "The run's submission could not be confirmed, so it may have started."
)

// failureReasonOf is the message of the first failed node the engine reported, or failureReasonStopped.
func failureReasonOf(event *gateway.JobCompleteEvent) string {
	if event != nil {
		for _, d := range event.FailedNodes {
			// Postgres text cannot hold NUL.
			if m := strings.TrimSpace(strings.ReplaceAll(d.Message, "\x00", "")); m != "" {
				return truncateFailureReason(m)
			}
		}
	}
	return failureReasonStopped
}

// maxFailureReasonBytes caps a failure reason, which is stored and sent in the webhook.
const maxFailureReasonBytes = 1024

// truncateFailureReason cuts m to maxFailureReasonBytes on a rune boundary, marking the cut with an ellipsis.
func truncateFailureReason(m string) string {
	if len(m) <= maxFailureReasonBytes {
		return m
	}
	const ellipsis = "…"
	cut := maxFailureReasonBytes - len(ellipsis)
	for cut > 0 && !utf8.RuneStart(m[cut]) {
		cut--
	}
	return m[:cut] + ellipsis
}

// workerStatusOf is the status a completion event reports, or "" for none.
func workerStatusOf(event *gateway.JobCompleteEvent) job.Status {
	if event == nil {
		return ""
	}
	switch event.Result {
	case "success":
		return job.StatusCompleted
	case "failed":
		return job.StatusFailed
	}
	return ""
}
