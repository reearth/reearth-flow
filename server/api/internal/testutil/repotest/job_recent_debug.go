package repotest

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// JobFindRecentDebugByProject checks repo.Job.FindRecentDebugByProject: each
// user's latest debug run on the project started at or after the cutoff,
// newest first, at most the limit, and never preview-schema probes.
func JobFindRecentDebugByProject(t *testing.T, r repo.Job) {
	t.Helper()
	ctx := context.Background()
	ws := accountsid.NewWorkspaceID()
	pid, otherProject := id.NewProjectID(), id.NewProjectID()
	aiko, ben, chie := accountsid.NewUserID(), accountsid.NewUserID(), accountsid.NewUserID()
	// Whole seconds, so the cutoff compares the same in every backend.
	since := time.Now().UTC().Truncate(time.Second).Add(-time.Hour)
	yes, no := true, false

	save := func(pid id.ProjectID, by *accountsid.UserID, startedAt time.Time, mode job.Mode, debug *bool) id.JobID {
		t.Helper()
		b := job.New().NewID().Workspace(ws).ProjectID(&pid).RunBy(by).
			Status(job.StatusCompleted).StartedAt(startedAt).Debug(debug)
		if mode != "" {
			b = b.Mode(mode)
		}
		j := b.MustBuild()
		require.NoError(t, r.Save(ctx, j))
		return j.ID()
	}

	save(pid, &aiko, since.Add(time.Minute), job.ModeRun, &yes) // superseded by Aiko's later run
	aikoLatest := save(pid, &aiko, since.Add(4*time.Minute), "", &yes)
	benLatest := save(pid, &ben, since, job.ModeRun, &yes)    // started exactly at the cutoff
	save(pid, nil, since.Add(time.Minute), job.ModeRun, &yes) // superseded by the later unrecorded run
	unrecorded := save(pid, nil, since.Add(2*time.Minute), job.ModeRun, &yes)
	save(pid, &chie, since.Add(-time.Second), job.ModeRun, &yes)            // before the cutoff
	save(pid, &chie, since.Add(5*time.Minute), job.ModePreviewSchema, &yes) // probe
	save(pid, &chie, since.Add(5*time.Minute), job.ModeRun, &no)            // not a debug run
	save(otherProject, &chie, since.Add(5*time.Minute), job.ModeRun, &yes)  // another project

	ids := func(limit int) []id.JobID {
		t.Helper()
		found, err := r.FindRecentDebugByProject(ctx, pid, since, limit)
		require.NoError(t, err)
		out := make([]id.JobID, 0, len(found))
		for _, j := range found {
			out = append(out, j.ID())
		}
		return out
	}

	assert.Equal(t, []id.JobID{aikoLatest, unrecorded, benLatest}, ids(10))
	assert.Equal(t, []id.JobID{aikoLatest, unrecorded}, ids(2), "keeps the newest within the limit")
}
