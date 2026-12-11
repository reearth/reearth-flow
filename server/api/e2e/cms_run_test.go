package e2e

import (
	"context"
	"encoding/json"
	"fmt"
	"net"
	"net/http/httptest"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/app"
	"github.com/reearth/reearth-flow/api/internal/app/config"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/pgtest"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/deployment"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	flowv1 "github.com/reearth/reearth-proto/gen/go/flow/v1"
	"github.com/reearth/reearthx/account/accountdomain/user"
	"github.com/reearth/reearthx/account/accountdomain/workspace"
	"github.com/reearth/reearthx/account/accountinfrastructure/accountmongo"
	"github.com/reearth/reearthx/mongox/mongotest"
	"github.com/samber/lo"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials/insecure"
)

// cmsBatch accepts or refuses every job and reports one status for all of them.
type cmsBatch struct {
	gateway.Batch
	status gateway.JobStatus
	mu     sync.Mutex
	refuse bool
}

func (b *cmsBatch) SubmitJob(context.Context, id.JobID, string, string, map[string]string, id.ProjectID, accountsid.WorkspaceID, *id.JobID, *uuid.UUID, time.Duration) (string, error) {
	if b.refuse {
		return "", fmt.Errorf("%w: batch refused the job", gateway.ErrJobNotSubmitted)
	}
	return "batch-" + uuid.NewString(), nil
}

func (b *cmsBatch) GetJobStatus(context.Context, string) (gateway.JobStatus, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.status, nil
}

func (b *cmsBatch) set(s gateway.JobStatus) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.status = s
}

// TestCMSRun runs a CMS trigger through the internal API and follows the job to its webhook.
func TestCMSRun(t *testing.T) {
	if testing.Short() {
		t.Skip("skipping test in short mode.")
	}
	ctx := context.Background()
	pool := pgtest.Connect(t)(t)
	mdb := mongotest.Connect(t)(t)
	acRepos := lo.Must(accountmongo.New(ctx, mdb.Client(), mdb.Name(), false, false, nil))
	repos := lo.Must(postgres.New(ctx, pool, acRepos))
	live := postgres.NewLiveStore(pool)

	writer := user.New().NewID().Name("writer").Email("writer@local.test").Workspace(workspace.NewID()).MustBuild()
	require.NoError(t, acRepos.User.Save(ctx, writer))
	reader := user.New().NewID().Name("reader").Email("reader@local.test").Workspace(workspace.NewID()).MustBuild()
	require.NoError(t, acRepos.User.Save(ctx, reader))
	ws := workspace.New().NewID().Name("team").Alias("team").Members(map[user.ID]workspace.Member{
		writer.ID(): {Role: workspace.RoleWriter},
		reader.ID(): {Role: workspace.RoleReader},
	}).MustBuild()
	require.NoError(t, acRepos.Workspace.Save(ctx, ws))
	wid := accountsid.MustWorkspaceID(ws.ID().String())

	d := deployment.New().NewID().Workspace(wid).Version("v1").Description("qc").
		WorkflowURL("https://example.com/qc.yml").MustBuild()
	require.NoError(t, repos.Deployment.Save(ctx, d))
	tr := trigger.New().NewID().Workspace(wid).Deployment(d.ID()).Description("on publish").Enabled(true).
		EventSource(trigger.EventSourceTypeCMS).CreatedAt(time.Now()).UpdatedAt(time.Now()).MustBuild()
	require.NoError(t, repos.Trigger.Save(ctx, tr))

	hook := &webhookReceiver{}
	hookSrv := httptest.NewServer(hook)
	t.Cleanup(hookSrv.Close)

	start := func(b gateway.Batch) flowv1.ReEarthFlowClient {
		srv := app.NewInternalAPIServer(&app.ServerConfig{
			Config:       &config.Config{InternalAPI_Token: internalAPIToken},
			Repos:        repos,
			AccountRepos: acRepos,
			Gateways:     &gateway.Container{File: initGateway().File, LiveStore: live, Batch: b},
		})
		l, err := net.Listen("tcp", "127.0.0.1:0")
		require.NoError(t, err)
		go func() { _ = srv.Serve(l) }()
		t.Cleanup(srv.Stop)
		conn, err := grpc.NewClient(l.Addr().String(), grpc.WithTransportCredentials(insecure.NewCredentials()))
		require.NoError(t, err)
		t.Cleanup(func() { _ = conn.Close() })
		return flowv1.NewReEarthFlowClient(conn)
	}
	run := func(c flowv1.ReEarthFlowClient, u *user.User, url *string) (*flowv1.RunTriggerResponse, error) {
		return c.RunTrigger(as(u), &flowv1.RunTriggerRequest{
			TriggerId: tr.ID().String(),
			Origin: &flowv1.JobOrigin{Origin: &flowv1.JobOrigin_CmsItem{CmsItem: &flowv1.CmsItemOrigin{
				ProjectId: "p1", ModelId: "m1", ItemId: "i1", ConnectionId: "c1", ItemTitle: "Shinjuku 3-chome",
			}}},
			NotificationUrl: url,
		})
	}

	t.Run("a failed run's reason reaches GetJob and the webhook", func(t *testing.T) {
		b := &cmsBatch{status: gateway.JobStatusRunning}
		c := start(b)
		url := hookSrv.URL + "/cms"

		res, err := run(c, writer, &url)

		require.NoError(t, err)
		jid := id.MustJobID(res.GetJob().GetId())
		stored, err := repos.Job.FindByID(ctx, jid)
		require.NoError(t, err)
		require.NotNil(t, stored.NotificationURL())
		assert.Equal(t, url, *stored.NotificationURL())
		assert.Nil(t, res.GetJob().FailureReason)

		reason := "Quality check failed: 12 buildings have invalid geometry."
		ev, _ := json.Marshal(gateway.JobCompleteEvent{
			Timestamp: time.Now().UTC(), JobID: jid.String(), WorkflowID: uuid.NewString(), Result: "failed",
			FailedNodes: []gateway.WireDiagnostic{{Code: "QC001", Category: "validation", Severity: "error", Message: reason}},
		})
		_, err = pool.Exec(ctx, `INSERT INTO job_complete_events (job_id, data) VALUES ($1, $2)`, jid.String(), string(ev))
		require.NoError(t, err)
		b.set(gateway.JobStatusFailed)

		got, err := c.GetJob(as(writer), &flowv1.GetJobRequest{JobId: jid.String()})

		require.NoError(t, err)
		assert.Equal(t, flowv1.JobStatus_JOB_STATUS_FAILED, got.GetJob().GetStatus())
		assert.Equal(t, reason, got.GetJob().GetFailureReason())
		require.Eventually(t, func() bool { return hook.count() == 1 }, 10*time.Second, 50*time.Millisecond)
		hook.mu.Lock()
		defer hook.mu.Unlock()
		assert.Equal(t, jid.String(), hook.bodies[0]["runId"])
		assert.Equal(t, "failed", hook.bodies[0]["status"])
		assert.Equal(t, reason, hook.bodies[0]["failureReason"])
	})

	t.Run("a workspace reader cannot run the trigger", func(t *testing.T) {
		_, err := run(start(&cmsBatch{status: gateway.JobStatusRunning}), reader, nil)

		assertCode(t, err, codes.PermissionDenied)
	})

	t.Run("a run Batch refuses is failed with a reason", func(t *testing.T) {
		refused := &webhookReceiver{}
		refusedSrv := httptest.NewServer(refused)
		t.Cleanup(refusedSrv.Close)
		c := start(&cmsBatch{refuse: true})
		url := refusedSrv.URL + "/cms"

		_, err := run(c, writer, &url)

		require.Error(t, err)
		var jobID string
		require.NoError(t, pool.QueryRow(ctx, `SELECT id FROM jobs WHERE trigger_id = $1 AND gcp_job_id = ''`, tr.ID().String()).Scan(&jobID))
		got, err := c.GetJob(as(writer), &flowv1.GetJobRequest{JobId: jobID})
		require.NoError(t, err)
		assert.Equal(t, flowv1.JobStatus_JOB_STATUS_FAILED, got.GetJob().GetStatus())
		assert.Equal(t, "The run could not be started.", got.GetJob().GetFailureReason())
		require.Eventually(t, func() bool { return refused.count() == 1 }, 10*time.Second, 50*time.Millisecond)
		refused.mu.Lock()
		defer refused.mu.Unlock()
		assert.Equal(t, jobID, refused.bodies[0]["runId"])
		assert.Equal(t, "failed", refused.bodies[0]["status"])
		assert.Equal(t, "The run could not be started.", refused.bodies[0]["failureReason"])
	})

	t.Run("a NUL in the failed node's message is dropped", func(t *testing.T) {
		b := &cmsBatch{status: gateway.JobStatusRunning}
		c := start(b)

		res, err := run(c, writer, nil)

		require.NoError(t, err)
		jid := res.GetJob().GetId()
		ev, _ := json.Marshal(gateway.JobCompleteEvent{
			Timestamp: time.Now().UTC(), JobID: jid, WorkflowID: uuid.NewString(), Result: "failed",
			FailedNodes: []gateway.WireDiagnostic{{Code: "QC001", Severity: "error", Message: "bad\x00 geometry"}},
		})
		_, err = pool.Exec(ctx, `INSERT INTO job_complete_events (job_id, data) VALUES ($1, $2)`, jid, string(ev))
		require.NoError(t, err)
		b.set(gateway.JobStatusFailed)

		got, err := c.GetJob(as(writer), &flowv1.GetJobRequest{JobId: jid})

		require.NoError(t, err)
		assert.Equal(t, flowv1.JobStatus_JOB_STATUS_FAILED, got.GetJob().GetStatus())
		assert.Equal(t, "bad geometry", got.GetJob().GetFailureReason())
	})
}
