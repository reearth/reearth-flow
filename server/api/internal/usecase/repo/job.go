package repo

import (
	"context"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
)

type Job interface {
	Filtered(WorkspaceFilter) Job
	FindByIDs(context.Context, id.JobIDList) ([]*job.Job, error)
	FindByID(context.Context, id.JobID) (*job.Job, error)
	FindByWorkspace(context.Context, accountsid.WorkspaceID, *interfaces.PaginationParam, *string) ([]*job.Job, *interfaces.PageBasedInfo, error)
	FindByProject(context.Context, id.ProjectID) ([]*job.Job, error)
	// FindRecentDebugByProject returns each user's latest debug run on the
	// project, newest first and at most limit. Runs with no recorded user count
	// as one user's. Preview-schema probes are not runs.
	FindRecentDebugByProject(ctx context.Context, pid id.ProjectID, limit int) ([]*job.Job, error)
	// CountRunningByWorkspace counts the workspace's pending and running debug
	// runs started at or after since. Deployment and trigger runs and
	// preview-schema probes are not counted: the plan caps debug runs at a
	// time, and the others only per day.
	CountRunningByWorkspace(ctx context.Context, ws accountsid.WorkspaceID, since time.Time) (int, error)
	// FindRunningByWorkspace returns the jobs CountRunningByWorkspace counts.
	FindRunningByWorkspace(ctx context.Context, ws accountsid.WorkspaceID, since time.Time) ([]*job.Job, error)
	// FindIDsToReconcile lists up to limit jobs in any workspace started at or after since that are unfinished, owe outputs, or owe a webhook whose claim lapsed by now.
	// Jobs never swept come first, then the least recently swept, each by start time.
	FindIDsToReconcile(ctx context.Context, since, now time.Time, limit int) (id.JobIDList, error)
	// MarkSwept records that the periodic sweep reconciled the job at at, touching nothing else.
	MarkSwept(ctx context.Context, jid id.JobID, at time.Time) error
	// FindByScheduledRun returns the job a time-driven trigger started for one
	// scheduled time, or rerror.ErrNotFound.
	FindByScheduledRun(ctx context.Context, run job.ScheduledRun) (*job.Job, error)
	// SaveIfRunningBelow saves a new job only while its workspace has fewer than
	// limit jobs as CountRunningByWorkspace counts them, and returns
	// interfaces.ErrJobAlreadyRunning otherwise. The count and the save are one
	// step: concurrent calls for a workspace, from any server instance, never
	// admit more than limit jobs between them. Like Save, it returns
	// interfaces.ErrScheduledRunInProgress for a job whose scheduled run another
	// job already has.
	SaveIfRunningBelow(ctx context.Context, j *job.Job, limit int, since time.Time) error
	RemoveByProject(context.Context, id.ProjectID) error
	// Save saves a job, and returns interfaces.ErrScheduledRunInProgress when
	// another job already has its scheduled run.
	Save(context.Context, *job.Job) error
	// SaveIfNotTerminal saves atomically unless the stored job is terminal, and reports whether it saved.
	SaveIfNotTerminal(context.Context, *job.Job) (bool, error)
	// ClaimNotification takes the job's webhook delivery until until, unless it was sent or a claim is live at now.
	ClaimNotification(ctx context.Context, jid id.JobID, now, until time.Time) (bool, error)
	// MarkNotified records the webhook as sent at at, touching nothing else.
	MarkNotified(ctx context.Context, jid id.JobID, at time.Time) error
	// DeferNotification holds an unsent webhook's claim until until, so no instance retries it sooner; it never shortens a claim.
	DeferNotification(ctx context.Context, jid id.JobID, until time.Time) error
	Remove(context.Context, id.JobID) error
}

func IterateJobsByWorkspace(repo Job, ctx context.Context, tid accountsid.WorkspaceID, batch int64, callback func([]*job.Job) error) error {
	page := 1
	for {
		pagination := &interfaces.PaginationParam{
			Page: &interfaces.PageBasedPaginationParam{
				Page:     page,
				PageSize: int(batch),
			},
		}

		jobs, info, err := repo.FindByWorkspace(ctx, tid, pagination, nil)
		if err != nil {
			return err
		}
		if len(jobs) == 0 {
			break
		}

		if err := callback(jobs); err != nil {
			return err
		}

		if int64(info.CurrentPage*info.TotalPages) >= int64(page*int(batch)) {
			break
		}

		page++
	}
	return nil
}
