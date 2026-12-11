package interactor

import (
	"context"
	"errors"
	"time"

	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/log"
)

// failJob marks an already-committed job row as failed after its Batch
// submission failed, including when Batch's answer was lost and the job may exist.
//
// Submission deliberately happens after the transaction commits, so without
// this the row would sit in PENDING forever with no cloud job behind it. The
// save is best-effort: the submission error is what the caller reports, and a
// failure here only leaves the row for the operator to clean up.
//
// The dispatch failure is usually the caller's context expiring (e.g. a
// trigger's HTTP deadline), so this detaches from cancellation while keeping
// values like trace/request id, and bounds the write with its own timeout.
func failJob(ctx context.Context, jobRepo repo.Job, j *job.Job, submitErr error) {
	ctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), 10*time.Second)
	defer cancel()

	j.SetStatus(job.StatusFailed)
	reason := failureReasonNotStarted
	if !errors.Is(submitErr, gateway.ErrJobNotSubmitted) {
		reason = failureReasonSubmitUnknown
	}
	j.SetFailureReason(&reason)
	if err := jobRepo.Save(ctx, j); err != nil {
		log.Errorfc(ctx, "interactor: could not mark job %s failed after a submission error: %v", j.ID(), err)
	}
	// The job has no Batch job ID yet, so its backend is given, not inferred.
	logJobEventOn(ctx, jobEventSubmitFailed, j, jobBackendBatch)
}
