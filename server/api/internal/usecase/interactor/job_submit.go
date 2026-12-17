package interactor

import (
	"context"

	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/log"
)

// submitJob saves j, submits it with submit and monitors it, outside any transaction, so a submitted job always keeps its record.
func submitJob(ctx context.Context, jobRepo repo.Job, jobs interfaces.Job, j *job.Job, notificationURL *string, submit func(context.Context) (string, error)) (*job.Job, error) {
	if err := jobRepo.Save(ctx, j); err != nil {
		return nil, err
	}

	gcpJobID, err := submit(ctx)
	// Writes after the submit must not be lost to a cancelled request, since Batch may already run the job.
	bg := context.WithoutCancel(ctx)
	if err != nil {
		log.Errorfc(ctx, "job: submission failed for job %s: %v", j.ID(), err)
		j.SetStatus(job.StatusFailed)
		if err := jobRepo.Save(bg, j); err != nil {
			log.Errorfc(ctx, "job: failed to mark job %s failed: %v", j.ID(), err)
		}
		return nil, err
	}

	j.SetGCPJobID(gcpJobID)
	if err := jobRepo.Save(bg, j); err != nil {
		log.Errorfc(ctx, "job: failed to save GCP job ID for job %s: %v", j.ID(), err)
	}

	if jobs != nil {
		if err := jobs.StartMonitoring(bg, j, notificationURL); err != nil {
			log.Errorfc(ctx, "job: failed to start monitoring for job %s: %v", j.ID(), err)
		}
	}
	return j, nil
}
