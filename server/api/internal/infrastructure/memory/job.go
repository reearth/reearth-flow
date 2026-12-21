package memory

import (
	"context"
	"sort"
	"strings"
	"sync"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
)

type Job struct {
	data map[id.JobID]*job.Job
	// saved is each job's status at its last save; data shares pointers, so it can't tell.
	saved map[id.JobID]job.Status
	// claims is until when each job's webhook delivery is held.
	claims map[id.JobID]time.Time
	// swept is when the periodic sweep last reconciled each job.
	swept map[id.JobID]time.Time
	lock  *sync.Mutex
	f     repo.WorkspaceFilter
}

func NewJob() *Job {
	return &Job{
		data:   map[id.JobID]*job.Job{},
		saved:  map[id.JobID]job.Status{},
		claims: map[id.JobID]time.Time{},
		swept:  map[id.JobID]time.Time{},
		lock:   &sync.Mutex{},
	}
}

func (r *Job) Filtered(f repo.WorkspaceFilter) repo.Job {
	return &Job{
		data:   r.data,
		saved:  r.saved,
		claims: r.claims,
		swept:  r.swept,
		f:      r.f.Merge(f),
		lock:   r.lock,
	}
}

func (r *Job) FindByWorkspace(ctx context.Context, id accountsid.WorkspaceID, pagination *interfaces.PaginationParam, keyword *string) ([]*job.Job, *interfaces.PageBasedInfo, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	if !r.f.CanRead(id) {
		return nil, interfaces.NewPageBasedInfo(0, 1, 1), nil
	}

	result := []*job.Job{}
	for _, j := range r.data {
		if j.Workspace() != id {
			continue
		}

		if keyword != nil && *keyword != "" {
			if !strings.Contains(strings.ToLower(j.ID().String()), strings.ToLower(*keyword)) {
				continue
			}
		}

		result = append(result, j)
	}

	total := int64(len(result))
	if total == 0 {
		return nil, interfaces.NewPageBasedInfo(0, 1, 1), nil
	}

	if pagination != nil && pagination.Page != nil {
		field := "startedAt"
		if pagination.Page.OrderBy != nil {
			field = *pagination.Page.OrderBy
		}

		ascending := false
		if pagination.Page.OrderDir != nil && *pagination.Page.OrderDir == "ASC" {
			ascending = true
		}

		sort.Slice(result, func(i, j int) bool {
			compare := func(less bool) bool {
				if ascending {
					return less
				}
				return !less
			}

			switch field {
			case "startedAt":
				ti := result[i].StartedAt()
				tj := result[j].StartedAt()
				if !ti.Equal(tj) {
					return compare(ti.Before(tj))
				}
				return compare(result[i].ID().String() < result[j].ID().String())
			case "completedAt":
				ti := result[i].CompletedAt()
				tj := result[j].CompletedAt()
				if ti == nil && tj == nil {
					return compare(result[i].ID().String() < result[j].ID().String())
				}
				if ti == nil {
					return compare(true)
				}
				if tj == nil {
					return compare(false)
				}
				if !ti.Equal(*tj) {
					return compare(ti.Before(*tj))
				}
				return compare(result[i].ID().String() < result[j].ID().String())
			case "status":
				si := result[i].Status()
				sj := result[j].Status()
				if si != sj {
					return compare(si < sj)
				}
				return compare(result[i].ID().String() < result[j].ID().String())
			default:
				ti := result[i].StartedAt()
				tj := result[j].StartedAt()
				if !ti.Equal(tj) {
					return compare(ti.Before(tj))
				}
				return compare(result[i].ID().String() < result[j].ID().String())
			}
		})

		// Apply pagination
		skip := (pagination.Page.Page - 1) * pagination.Page.PageSize
		if skip >= len(result) {
			return nil, interfaces.NewPageBasedInfo(total, pagination.Page.Page, pagination.Page.PageSize), nil
		}

		end := skip + pagination.Page.PageSize
		if end > len(result) {
			end = len(result)
		}

		return result[skip:end], interfaces.NewPageBasedInfo(total, pagination.Page.Page, pagination.Page.PageSize), nil
	}

	return result, interfaces.NewPageBasedInfo(total, 1, int(total)), nil
}

func (r *Job) FindByID(ctx context.Context, id id.JobID) (*job.Job, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	if j, ok := r.data[id]; ok && r.f.CanRead(j.Workspace()) {
		return j, nil
	}
	return nil, rerror.ErrNotFound
}

func (r *Job) FindByScheduledRun(_ context.Context, run job.ScheduledRun) (*job.Job, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	for _, j := range r.data {
		if sameScheduledRun(j.ScheduledRun(), &run) && r.f.CanRead(j.Workspace()) {
			return j, nil
		}
	}
	return nil, rerror.ErrNotFound
}

func sameScheduledRun(a, b *job.ScheduledRun) bool {
	return a != nil && b != nil && a.Trigger == b.Trigger && a.At.Equal(b.At)
}

func (r *Job) FindByIDs(ctx context.Context, ids id.JobIDList) ([]*job.Job, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	result := []*job.Job{}
	for _, id := range ids {
		if j, ok := r.data[id]; ok && r.f.CanRead(j.Workspace()) {
			result = append(result, j)
			continue
		}
		result = append(result, nil)
	}
	return result, nil
}

func (r *Job) Save(ctx context.Context, j *job.Job) error {
	log.Debugfc(ctx, "Saving job - ID: ")
	if !r.f.CanWrite(j.Workspace()) {
		return repo.ErrOperationDenied
	}

	r.lock.Lock()
	defer r.lock.Unlock()

	if r.scheduledRunTaken(j) {
		return interfaces.ErrScheduledRunInProgress
	}
	r.data[j.ID()] = j
	r.saved[j.ID()] = j.Status()
	return nil
}

func (r *Job) SaveIfNotTerminal(_ context.Context, j *job.Job) (bool, error) {
	if !r.f.CanWrite(j.Workspace()) {
		return false, repo.ErrOperationDenied
	}

	r.lock.Lock()
	defer r.lock.Unlock()

	if s, ok := r.saved[j.ID()]; ok && s.IsTerminal() {
		return false, nil
	}
	if r.scheduledRunTaken(j) {
		return false, interfaces.ErrScheduledRunInProgress
	}
	r.data[j.ID()] = j
	r.saved[j.ID()] = j.Status()
	return true, nil
}

// scheduledRunTaken reports whether another job already has j's scheduled run.
func (r *Job) scheduledRunTaken(j *job.Job) bool {
	for _, other := range r.data {
		if other.ID() != j.ID() && sameScheduledRun(other.ScheduledRun(), j.ScheduledRun()) {
			return true
		}
	}
	return false
}

func (r *Job) CountRunningByWorkspace(_ context.Context, ws accountsid.WorkspaceID, since time.Time) (int, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	if !r.f.CanRead(ws) {
		return 0, repo.ErrOperationDenied
	}
	return len(r.running(ws, since)), nil
}

func (r *Job) FindRunningByWorkspace(_ context.Context, ws accountsid.WorkspaceID, since time.Time) ([]*job.Job, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	if !r.f.CanRead(ws) {
		return nil, repo.ErrOperationDenied
	}
	return r.running(ws, since), nil
}

func (r *Job) SaveIfRunningBelow(_ context.Context, j *job.Job, limit int, since time.Time) error {
	if !r.f.CanWrite(j.Workspace()) {
		return repo.ErrOperationDenied
	}

	r.lock.Lock()
	defer r.lock.Unlock()

	if len(r.running(j.Workspace(), since)) >= limit {
		return interfaces.ErrJobAlreadyRunning
	}
	if r.scheduledRunTaken(j) {
		return interfaces.ErrScheduledRunInProgress
	}
	r.data[j.ID()] = j
	r.saved[j.ID()] = j.Status()
	return nil
}

// running must be called with r.lock held.
func (r *Job) running(ws accountsid.WorkspaceID, since time.Time) []*job.Job {
	var res []*job.Job
	for _, j := range r.data {
		if j.Workspace() != ws || j.Debug() == nil || !*j.Debug() || j.Mode() == job.ModePreviewSchema || j.StartedAt().Before(since) {
			continue
		}
		if s := j.Status(); s == job.StatusPending || s == job.StatusRunning {
			res = append(res, j)
		}
	}
	sort.Slice(res, func(a, b int) bool { return res[a].StartedAt().Before(res[b].StartedAt()) })
	return res
}

func (r *Job) FindIDsToReconcile(_ context.Context, since, now time.Time, limit int) (id.JobIDList, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	var due []*job.Job
	for jid, j := range r.data {
		if j.StartedAt().Before(since) {
			continue
		}
		claim, held := r.claims[jid]
		owesWebhook := j.NotificationURL() != nil && j.NotifiedAt() == nil && (!held || claim.Before(now))
		if !r.saved[jid].IsTerminal() || j.ArtifactsPending() || owesWebhook {
			due = append(due, j)
		}
	}
	sort.Slice(due, func(a, b int) bool {
		sa, aSwept := r.swept[due[a].ID()]
		sb, bSwept := r.swept[due[b].ID()]
		if aSwept != bSwept {
			return !aSwept
		}
		if !sa.Equal(sb) {
			return sa.Before(sb)
		}
		return due[a].StartedAt().Before(due[b].StartedAt())
	})
	ids := id.JobIDList{}
	for _, j := range due {
		if len(ids) >= limit {
			break
		}
		ids = append(ids, j.ID())
	}
	return ids, nil
}

func (r *Job) FindByProject(ctx context.Context, projectID id.ProjectID) ([]*job.Job, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	var result []*job.Job
	for _, j := range r.data {
		pid := j.ProjectID()
		if pid == nil || *pid != projectID {
			continue
		}
		if debug := j.Debug(); debug == nil || !*debug {
			continue
		}
		// Exclude preview-schema jobs from run history (mirrors postgres.Job.FindByProject).
		if j.Mode() == job.ModePreviewSchema {
			continue
		}
		result = append(result, j)
	}
	return result, nil
}

func (r *Job) FindRecentDebugByProject(ctx context.Context, projectID id.ProjectID, limit int) ([]*job.Job, error) {
	all, err := r.FindByProject(ctx, projectID)
	if err != nil {
		return nil, err
	}
	result := make([]*job.Job, 0, len(all))
	for _, j := range all {
		if r.f.CanRead(j.Workspace()) {
			result = append(result, j)
		}
	}
	sort.SliceStable(result, func(a, b int) bool {
		return result[a].StartedAt().After(result[b].StartedAt())
	})
	// Newest first, so the first run seen for each user is their latest.
	seen := make(map[string]struct{}, len(result))
	latest := result[:0]
	for _, j := range result {
		by := ""
		if uid := j.RunBy(); uid != nil {
			by = uid.String()
		}
		if _, ok := seen[by]; ok {
			continue
		}
		seen[by] = struct{}{}
		latest = append(latest, j)
	}
	result = latest
	if len(result) > limit {
		result = result[:limit]
	}
	return result, nil
}

func (r *Job) RemoveByProject(ctx context.Context, projectID id.ProjectID) error {
	r.lock.Lock()
	defer r.lock.Unlock()

	for jid, j := range r.data {
		pid := j.ProjectID()
		if pid == nil || *pid != projectID {
			continue
		}
		if debug := j.Debug(); debug == nil || !*debug {
			continue
		}
		delete(r.data, jid)
		delete(r.saved, jid)
	}
	return nil
}

func (r *Job) ClaimNotification(_ context.Context, jid id.JobID, now, until time.Time) (bool, error) {
	r.lock.Lock()
	defer r.lock.Unlock()

	if c, ok := r.claims[jid]; ok && !c.Before(now) {
		return false, nil
	}
	r.claims[jid] = until
	return true, nil
}

func (r *Job) MarkSwept(_ context.Context, jid id.JobID, at time.Time) error {
	r.lock.Lock()
	defer r.lock.Unlock()

	if _, ok := r.data[jid]; ok {
		r.swept[jid] = at
	}
	return nil
}

func (r *Job) DeferNotification(_ context.Context, jid id.JobID, until time.Time) error {
	r.lock.Lock()
	defer r.lock.Unlock()

	if j, ok := r.data[jid]; ok && j.NotifiedAt() == nil && r.claims[jid].Before(until) {
		r.claims[jid] = until
	}
	return nil
}

func (r *Job) MarkNotified(_ context.Context, jid id.JobID, at time.Time) error {
	r.lock.Lock()
	defer r.lock.Unlock()

	if j, ok := r.data[jid]; ok {
		j.SetNotifiedAt(&at)
	}
	// Held for good, so a stale save that clears notifiedAt cannot make it claimable again.
	r.claims[jid] = time.Date(9999, 12, 31, 0, 0, 0, 0, time.UTC)
	return nil
}

func (r *Job) Remove(ctx context.Context, id id.JobID) error {
	r.lock.Lock()
	defer r.lock.Unlock()

	if j, ok := r.data[id]; ok && r.f.CanWrite(j.Workspace()) {
		delete(r.data, id)
		delete(r.saved, id)
	}
	return nil
}
