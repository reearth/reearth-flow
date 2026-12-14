package interactor

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestJobWorkflowURL(t *testing.T) {
	t.Parallel()

	// The fixture's batch refuses every job, so each run below fails after its
	// job is saved; the saved job is what is checked.

	t.Run("a deployment run records the deployment's workflow", func(t *testing.T) {
		t.Parallel()
		f := newParamFixture(t)
		d := f.deployment(t)
		i := NewDeployment(f.repo, f.gw, f.job, f.perm, nil)

		_, _ = i.Execute(f.ctx, interfaces.ExecuteDeploymentParam{DeploymentID: d.ID()})

		assert.Equal(t, d.WorkflowURL(), f.recordedJob(t).WorkflowURL())
	})

	t.Run("a CMS run records the deployment's workflow", func(t *testing.T) {
		t.Parallel()
		f := newParamFixture(t)
		d := f.deployment(t)
		tr := f.cmsTrigger(t, d, true)
		i := NewTrigger(f.repo, f.gw, f.job, f.perm)

		_, _ = i.ExecuteCMSTrigger(f.ctx, interfaces.ExecuteCMSTriggerParam{TriggerID: tr.ID(), Origin: cmsOrigin()})

		assert.Equal(t, d.WorkflowURL(), f.recordedJob(t).WorkflowURL())
	})

	t.Run("an API trigger run records the deployment's workflow", func(t *testing.T) {
		t.Parallel()
		f := newParamFixture(t)
		d := f.deployment(t)
		tr := trigger.New().NewID().Workspace(f.ws).Deployment(d.ID()).Description("t").Enabled(true).
			EventSource(trigger.EventSourceTypeAPIDriven).AuthTokenHash(trigger.HashAuthToken("secret")).
			CreatedAt(time.Now()).UpdatedAt(time.Now()).MustBuild()
		require.NoError(t, f.repo.Trigger.Save(f.ctx, tr))
		i := NewTrigger(f.repo, f.gw, f.job, f.perm)

		_, _ = i.ExecuteAPITrigger(f.ctx, interfaces.ExecuteAPITriggerParam{TriggerID: tr.ID(), AuthenticationToken: "secret"})

		assert.Equal(t, d.WorkflowURL(), f.recordedJob(t).WorkflowURL())
	})

	t.Run("a scheduled run records the deployment's workflow", func(t *testing.T) {
		t.Parallel()
		f := newParamFixture(t)
		d := f.deployment(t)
		tr := f.trigger(t, d)
		i := NewTrigger(f.repo, f.gw, f.job, f.perm)

		_, _ = i.ExecuteTimeDrivenTrigger(f.ctx, interfaces.ExecuteTimeDrivenTriggerParam{TriggerID: tr.ID()})

		assert.Equal(t, d.WorkflowURL(), f.recordedJob(t).WorkflowURL())
	})

	t.Run("a debug run records the workflow it uploaded", func(t *testing.T) {
		t.Parallel()
		_, ctx := runByUserContext()
		uc, jobRepo, prj := newRunByProjectInteractor(t)

		got, err := uc.Run(ctx, interfaces.RunProjectParam{ProjectID: prj, Workflow: newWorkflowFile()})
		require.NoError(t, err)

		saved, err := jobRepo.FindByID(ctx, got.ID())
		require.NoError(t, err)
		assert.Equal(t, "gs://bucket/workflows/wf.json", saved.WorkflowURL())
	})

	t.Run("a schema preview records the workflow it uploaded", func(t *testing.T) {
		t.Parallel()
		_, ctx := runByUserContext()
		uc, jobRepo, prj := newRunByProjectInteractor(t)

		got, err := uc.PreviewSchema(ctx, interfaces.PreviewSchemaParam{ProjectID: prj, Workflow: newWorkflowFile()})
		require.NoError(t, err)

		saved, err := jobRepo.FindByID(ctx, got.ID())
		require.NoError(t, err)
		assert.Equal(t, "gs://bucket/workflows/wf.json", saved.WorkflowURL())
	})
}

type jobWorkflowFixture struct {
	uc  *Job
	ids map[string]id.JobID
	ws  accountsid.WorkspaceID
}

// newJobWorkflowFixture saves one job per workflow URL, keyed by the name
// given, and serves the workflow files that exist.
func newJobWorkflowFixture(t *testing.T, checker gateway.PermissionChecker) jobWorkflowFixture {
	t.Helper()
	ctx := context.Background()
	ws := accountsid.NewWorkspaceID()
	jobRepo := memory.NewJob()
	files := workflowFile{workflows: map[string]string{
		"editor.json": `{"id":"wf","entryGraphId":"g","graphs":[{"id":"g","nodes":[{"id":"n","with":{"count":3}}]}]}`,
		"hand.yml":    "id: wf\nentryGraphId: g\n",
	}}

	ids := map[string]id.JobID{}
	for name, u := range map[string]string{
		"editor":   "https://example.com/workflows/editor.json",
		"hand":     "https://example.com/workflows/hand.yml",
		"gone":     "https://example.com/workflows/gone.json",
		"recorded": "",
	} {
		j := job.New().NewID().Workspace(ws).Status(job.StatusCompleted).StartedAt(time.Now()).
			WorkflowURL(u).MustBuild()
		require.NoError(t, jobRepo.Save(ctx, j))
		ids[name] = j.ID()
	}

	return jobWorkflowFixture{
		uc:  &Job{jobRepo: jobRepo, file: files, permissionChecker: checker},
		ws:  ws,
		ids: ids,
	}
}

func TestJob_FindWorkflow(t *testing.T) {
	t.Parallel()

	t.Run("returns the workflow after checking job read on the job's workspace", func(t *testing.T) {
		t.Parallel()
		checker := &recordingChecker{allow: true}
		f := newJobWorkflowFixture(t, checker)

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["editor"])

		require.NoError(t, err)
		assert.Equal(t, map[string]any{
			"id":           "wf",
			"entryGraphId": "g",
			"graphs": []any{map[string]any{
				"id":    "g",
				"nodes": []any{map[string]any{"id": "n", "with": map[string]any{"count": float64(3)}}},
			}},
		}, got)
		assert.Equal(t, rbac.ResourceJob, checker.gotResource)
		assert.Equal(t, rbac.ActionRead, checker.gotAction)
		assert.Equal(t, []accountsid.WorkspaceID{f.ws}, checker.gotWorkspace)
	})

	t.Run("reads a workflow uploaded by hand as YAML", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, &recordingChecker{allow: true})

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["hand"])

		require.NoError(t, err)
		assert.Equal(t, map[string]any{"id": "wf", "entryGraphId": "g"}, got)
	})

	t.Run("lets a reader see the workflow", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, policyChecker("reader"))

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["editor"])

		require.NoError(t, err)
		assert.NotNil(t, got)
	})

	t.Run("refuses a caller with no role in the workspace", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, policyChecker(""))

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["editor"])

		require.Error(t, err)
		assert.Nil(t, got)
	})

	t.Run("a job with no workflow recorded has none", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, &recordingChecker{allow: true})

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["recorded"])

		require.NoError(t, err)
		assert.Nil(t, got)
	})

	t.Run("a workflow file that no longer exists gives none", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, &recordingChecker{allow: true})

		got, err := f.uc.FindWorkflow(context.Background(), f.ids["gone"])

		require.NoError(t, err)
		assert.Nil(t, got)
	})

	t.Run("reports a missing job as not found", func(t *testing.T) {
		t.Parallel()
		f := newJobWorkflowFixture(t, &recordingChecker{allow: true})

		got, err := f.uc.FindWorkflow(context.Background(), id.NewJobID())

		assert.ErrorIs(t, err, rerror.ErrNotFound)
		assert.Nil(t, got)
	})
}
