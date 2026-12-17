package interactor

import (
	"context"
	"os"
	"sync"
	"testing"
	"time"

	"github.com/google/uuid"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/mongo"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/deployment"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/appx"
	"github.com/reearth/reearthx/mongox"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	mongodriver "go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
)

// Runs against REEARTH_FLOW_DB with transactions enabled, as in production; a replica set reproduces the WriteConflict of a shared transaction.
func TestTrigger_ExecuteAPITrigger_ConcurrentRunsOnMongo(t *testing.T) {
	uri := os.Getenv("REEARTH_FLOW_DB")
	if uri == "" {
		t.Skip("REEARTH_FLOW_DB is not set")
	}

	connectCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	mc, err := mongodriver.Connect(connectCtx, options.Client().ApplyURI(uri))
	require.NoError(t, err)
	db := mc.Database("test_" + uuid.NewString())
	t.Cleanup(func() {
		_ = db.Drop(context.Background())
		_ = mc.Disconnect(context.Background())
	})

	ctx := adapter.AttachAuthInfo(context.Background(), &appx.AuthInfo{Token: "token"})
	ctx = adapter.AttachUser(ctx, accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild())

	client := mongox.NewClientWithDatabase(db).WithTransaction()
	repos := &repo.Container{
		Trigger:     mongo.NewTrigger(client),
		Deployment:  mongo.NewDeployment(client),
		Job:         mongo.NewJob(client),
		Transaction: client.Transaction(),
	}
	wid := accountsid.NewWorkspaceID()
	d := deployment.New().NewID().Workspace(wid).WorkflowURL("gs://bucket/workflow.yaml").Version("v1").MustBuild()
	trg := trigger.New().NewID().Workspace(wid).Deployment(d.ID()).Description("run").EventSource("API_DRIVEN").AuthToken("token123").Enabled(true).MustBuild()
	require.NoError(t, repos.Deployment.Save(ctx, d))
	require.NoError(t, repos.Trigger.Save(ctx, trg))

	batch := &runBatch{jobs: repos.Job}
	allow := NewMockPermissionChecker(func(context.Context, *appx.AuthInfo, string, string, string) (bool, error) {
		return true, nil
	})
	i := NewTrigger(repos, &gateway.Container{Batch: batch, File: runFile{}}, &monitoredJobs{}, allow)

	const runs = 8
	var wg sync.WaitGroup
	errs := make([]error, runs)
	for n := range runs {
		wg.Add(1)
		go func() {
			defer wg.Done()
			_, errs[n] = i.ExecuteAPITrigger(ctx, interfaces.ExecuteAPITriggerParam{AuthenticationToken: "token123", TriggerID: trg.ID()})
		}()
	}
	wg.Wait()

	for n := range runs {
		assert.NoError(t, errs[n])
	}
	require.Equal(t, runs, batch.count())
	for _, jid := range batch.submitted {
		saved, err := repos.Job.FindByID(context.Background(), jid)
		require.NoError(t, err, "Batch job %s has no job record", jid)
		assert.NotEqual(t, job.StatusFailed, saved.Status())
		assert.NotEmpty(t, saved.GCPJobID())
	}
}
