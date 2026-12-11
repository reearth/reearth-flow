package e2e

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/app"
	"github.com/reearth/reearth-flow/api/internal/app/config"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/gql"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/pgtest"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/account/accountinfrastructure/accountmongo"
	"github.com/reearth/reearthx/mongox/mongotest"
	"github.com/samber/lo"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"google.golang.org/api/idtoken"
)

const (
	pushServiceAccount = "flow-job-complete-push@project.iam.gserviceaccount.com"
	pushAudience       = "https://api.flow.test"
)

// pushBatch reports a Batch status per Batch job name.
type pushBatch struct {
	gateway.Batch
	status map[string]gateway.JobStatus
	mu     sync.Mutex
}

func (b *pushBatch) GetJobStatus(_ context.Context, name string) (gateway.JobStatus, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.status[name], nil
}

func (b *pushBatch) set(name string, s gateway.JobStatus) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.status[name] = s
}

// pushFile fails to list the outputs of the jobs in failing.
type pushFile struct {
	gateway.File
	failing map[string]bool
	mu      sync.Mutex
}

func (f *pushFile) ListJobArtifacts(ctx context.Context, jobID string) ([]string, error) {
	f.mu.Lock()
	fail := f.failing[jobID]
	f.mu.Unlock()
	if fail {
		return nil, errors.New("storage unavailable")
	}
	return f.File.ListJobArtifacts(ctx, jobID)
}

func (f *pushFile) setFailing(jobID string, fail bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.failing[jobID] = fail
}

// pushTokens stands in for Google: the token "push" is the push service account's, any other token is refused.
func pushTokens(_ context.Context, token, audience string) (*idtoken.Payload, error) {
	if token != "push" || audience != pushAudience {
		return nil, errors.New("idtoken: invalid token")
	}
	return &idtoken.Payload{Audience: audience, Claims: map[string]any{"email": pushServiceAccount, "email_verified": true}}, nil
}

// TestJobCompletePush drives the push endpoint of the real HTTP server over Postgres, as a Pub/Sub push subscription would.
func TestJobCompletePush(t *testing.T) {
	t.Parallel()
	if testing.Short() {
		t.Skip("skipping test in short mode.")
	}
	ctx := context.Background()
	pool := pgtest.Connect(t)(t)
	mdb := mongotest.Connect(t)(t)
	acRepos := lo.Must(accountmongo.New(ctx, mdb.Client(), mdb.Name(), false, false, nil))
	repos := lo.Must(postgres.New(ctx, pool, acRepos))
	batch := &pushBatch{status: map[string]gateway.JobStatus{}}
	file := &pushFile{File: initGateway().File, failing: map[string]bool{}}

	srv := httptest.NewServer(app.NewServer(ctx, &app.ServerConfig{
		Config: &config.Config{
			Host:                    pushAudience,
			JobCompletePush_SAEmail: pushServiceAccount,
			AuthSrv:                 config.AuthSrvConfig{Disabled: true},
		},
		Repos:            repos,
		AccountRepos:     acRepos,
		AccountGQLClient: gql.NewMockClient(&gql.MockClientParam{}),
		Gateways:         &gateway.Container{File: file, Batch: batch, LiveStore: postgres.NewLiveStore(pool)},
		IDTokenValidator: pushTokens,
		Debug:            true,
	}))
	t.Cleanup(srv.Close)

	wid := accountsid.NewWorkspaceID()
	startedAt := time.Now().Add(-time.Hour).UTC().Truncate(time.Second)
	runningBatchJob := func(t *testing.T) *job.Job {
		t.Helper()
		did := id.NewDeploymentID()
		running := job.StatusRunning
		j := job.New().NewID().Workspace(wid).Deployment(&did).GCPJobID("batch-" + uuid.NewString()).
			Status(job.StatusRunning).BatchStatus(&running).StartedAt(startedAt).MustBuild()
		require.NoError(t, repos.Job.Save(ctx, j))
		batch.set(j.GCPJobID(), gateway.JobStatusRunning)
		return j
	}
	push := func(t *testing.T, token string, j *job.Job, result string, finishedAt time.Time) int {
		t.Helper()
		event, err := json.Marshal(gateway.JobCompleteEvent{Timestamp: finishedAt, JobID: j.ID().String(), WorkflowID: uuid.NewString(), Result: result})
		require.NoError(t, err)
		body := `{"message":{"messageId":"1","data":"` + base64.StdEncoding.EncodeToString(event) + `"},"subscription":"projects/p/subscriptions/flow-job-complete-push"}`
		req, err := http.NewRequestWithContext(ctx, http.MethodPost, srv.URL+"/api/jobs/complete-events", strings.NewReader(body))
		require.NoError(t, err)
		req.Header.Set("Content-Type", "application/json")
		if token != "" {
			req.Header.Set("Authorization", "Bearer "+token)
		}
		res, err := srv.Client().Do(req)
		require.NoError(t, err)
		require.NoError(t, res.Body.Close())
		return res.StatusCode
	}
	storedJob := func(t *testing.T, j *job.Job) *job.Job {
		t.Helper()
		got, err := repos.Job.FindByID(ctx, j.ID())
		require.NoError(t, err)
		return got
	}

	t.Run("a push without the push service account's token is refused and changes nothing", func(t *testing.T) {
		t.Parallel()
		j := runningBatchJob(t)
		batch.set(j.GCPJobID(), gateway.JobStatusCompleted)

		assert.Equal(t, http.StatusUnauthorized, push(t, "", j, "success", time.Now()))
		assert.Equal(t, http.StatusUnauthorized, push(t, "forged", j, "success", time.Now()))
		assert.Equal(t, job.StatusRunning, storedJob(t, j).Status())
	})

	t.Run("a push while Batch still runs is redelivered, then finishes the job with the worker's finish time", func(t *testing.T) {
		t.Parallel()
		j := runningBatchJob(t)
		finishedAt := time.Now().Add(-time.Minute).UTC().Truncate(time.Second)

		assert.Equal(t, http.StatusServiceUnavailable, push(t, "push", j, "success", finishedAt))
		assert.Equal(t, job.StatusRunning, storedJob(t, j).Status())

		batch.set(j.GCPJobID(), gateway.JobStatusCompleted)
		assert.Equal(t, http.StatusNoContent, push(t, "push", j, "success", finishedAt))

		got := storedJob(t, j)
		assert.Equal(t, job.StatusCompleted, got.Status())
		require.NotNil(t, got.CompletedAt())
		assert.True(t, finishedAt.Equal(*got.CompletedAt()), "completedAt %v is the pushed finish time %v", got.CompletedAt(), finishedAt)
	})

	t.Run("a failed run is finished as failed even though Batch succeeded", func(t *testing.T) {
		t.Parallel()
		j := runningBatchJob(t)
		batch.set(j.GCPJobID(), gateway.JobStatusCompleted)

		assert.Equal(t, http.StatusNoContent, push(t, "push", j, "failed", time.Now()))

		assert.Equal(t, job.StatusFailed, storedJob(t, j).Status())
	})

	t.Run("a finished job whose outputs cannot be listed is redelivered until they are", func(t *testing.T) {
		t.Parallel()
		j := runningBatchJob(t)
		batch.set(j.GCPJobID(), gateway.JobStatusCompleted)
		file.setFailing(j.ID().String(), true)

		assert.Equal(t, http.StatusServiceUnavailable, push(t, "push", j, "success", time.Now()))
		got := storedJob(t, j)
		assert.Equal(t, job.StatusCompleted, got.Status())
		assert.True(t, got.ArtifactsPending())

		file.setFailing(j.ID().String(), false)
		assert.Equal(t, http.StatusNoContent, push(t, "push", j, "success", time.Now()))
		assert.False(t, storedJob(t, j).ArtifactsPending())
	})

	t.Run("a redelivered push for a finished job is acked and changes nothing", func(t *testing.T) {
		t.Parallel()
		j := runningBatchJob(t)
		batch.set(j.GCPJobID(), gateway.JobStatusCompleted)
		finishedAt := time.Now().Add(-time.Minute).UTC().Truncate(time.Second)
		require.Equal(t, http.StatusNoContent, push(t, "push", j, "success", finishedAt))

		assert.Equal(t, http.StatusNoContent, push(t, "push", j, "failed", time.Now()))

		got := storedJob(t, j)
		assert.Equal(t, job.StatusCompleted, got.Status())
		assert.True(t, finishedAt.Equal(*got.CompletedAt()))
	})

	t.Run("a push for an unknown job is acked", func(t *testing.T) {
		t.Parallel()
		unknown := job.New().NewID().Workspace(wid).Status(job.StatusRunning).StartedAt(startedAt).MustBuild()

		assert.Equal(t, http.StatusNoContent, push(t, "push", unknown, "success", time.Now()))
	})
}
