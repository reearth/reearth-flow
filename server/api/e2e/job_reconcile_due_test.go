package e2e

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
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
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/account/accountinfrastructure/accountmongo"
	"github.com/reearth/reearthx/mongox/mongotest"
	"github.com/samber/lo"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"google.golang.org/api/idtoken"
)

const (
	schedulerServiceAccount = "flow-scheduler@project.iam.gserviceaccount.com"
	schedulerAudience       = "https://api.flow.test"
)

// schedulerTokens stands in for Google: the token "scheduler" is the scheduler service account's, any other token is refused.
func schedulerTokens(_ context.Context, token, audience string) (*idtoken.Payload, error) {
	if token != "scheduler" || audience != schedulerAudience {
		return nil, errors.New("idtoken: invalid token")
	}
	return &idtoken.Payload{Audience: audience, Claims: map[string]any{"email": schedulerServiceAccount, "email_verified": true}}, nil
}

// TestJobReconcileDue drives the sweep endpoint of the real HTTP server over Postgres, as Cloud Scheduler would.
func TestJobReconcileDue(t *testing.T) {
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

	srv := httptest.NewServer(app.NewServer(ctx, &app.ServerConfig{
		Config: &config.Config{
			Host:              schedulerAudience,
			Scheduler_SAEmail: schedulerServiceAccount,
			AuthSrv:           config.AuthSrvConfig{Disabled: true},
		},
		Repos:            repos,
		AccountRepos:     acRepos,
		AccountGQLClient: gql.NewMockClient(&gql.MockClientParam{}),
		Gateways:         &gateway.Container{File: initGateway().File, Batch: batch, LiveStore: postgres.NewLiveStore(pool)},
		IDTokenValidator: schedulerTokens,
		Debug:            true,
	}))
	t.Cleanup(srv.Close)

	wid := accountsid.NewWorkspaceID()
	batchJob := func(t *testing.T, startedAt time.Time, s gateway.JobStatus) *job.Job {
		t.Helper()
		running := job.StatusRunning
		j := job.New().NewID().Workspace(wid).GCPJobID("batch-" + uuid.NewString()).
			Status(job.StatusRunning).BatchStatus(&running).StartedAt(startedAt).MustBuild()
		require.NoError(t, repos.Job.Save(ctx, j))
		batch.set(j.GCPJobID(), s)
		return j
	}
	cloudRunJob := func(t *testing.T, startedAt time.Time) *job.Job {
		t.Helper()
		debug := true
		j := job.New().NewID().Workspace(wid).Debug(&debug).Status(job.StatusRunning).StartedAt(startedAt).MustBuild()
		require.NoError(t, repos.Job.Save(ctx, j))
		return j
	}
	sweep := func(t *testing.T, token string) (int, interfaces.ReconcileDueResult) {
		t.Helper()
		req, err := http.NewRequestWithContext(ctx, http.MethodPost, srv.URL+"/api/jobs/reconcile", nil)
		require.NoError(t, err)
		if token != "" {
			req.Header.Set("Authorization", "Bearer "+token)
		}
		res, err := srv.Client().Do(req)
		require.NoError(t, err)
		defer func() { require.NoError(t, res.Body.Close()) }()
		var got interfaces.ReconcileDueResult
		if res.StatusCode == http.StatusOK {
			require.NoError(t, json.NewDecoder(res.Body).Decode(&got))
		}
		return res.StatusCode, got
	}
	status := func(t *testing.T, j *job.Job) job.Status {
		t.Helper()
		got, err := repos.Job.FindByID(ctx, j.ID())
		require.NoError(t, err)
		return got.Status()
	}

	now := time.Now().UTC().Truncate(time.Second)
	batchDone := batchJob(t, now.Add(-3*time.Hour), gateway.JobStatusCompleted)
	batchBusy := batchJob(t, now.Add(-time.Hour), gateway.JobStatusRunning)
	tooOld := batchJob(t, now.Add(-8*24*time.Hour), gateway.JobStatusCompleted)
	cloudRunOverdue := cloudRunJob(t, now.Add(-2*time.Hour))
	cloudRunRecent := cloudRunJob(t, now.Add(-10*time.Minute))

	code, _ := sweep(t, "")
	assert.Equal(t, http.StatusUnauthorized, code)
	code, _ = sweep(t, "forged")
	assert.Equal(t, http.StatusUnauthorized, code)
	assert.Equal(t, job.StatusRunning, status(t, batchDone), "a refused call changes nothing")

	code, res := sweep(t, "scheduler")
	require.Equal(t, http.StatusOK, code)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 4, Unfinished: 2}, res)
	assert.Equal(t, job.StatusCompleted, status(t, batchDone), "Batch finished it with no completion event")
	assert.Equal(t, job.StatusRunning, status(t, batchBusy))
	assert.Equal(t, job.StatusFailed, status(t, cloudRunOverdue), "no result can arrive any more")
	assert.Equal(t, job.StatusRunning, status(t, cloudRunRecent))
	assert.Equal(t, job.StatusRunning, status(t, tooOld), "started before the sweep's window")

	code, res = sweep(t, "scheduler")
	require.Equal(t, http.StatusOK, code)
	assert.Equal(t, interfaces.ReconcileDueResult{Checked: 2, Unfinished: 2}, res, "finished jobs are not swept again")
}
