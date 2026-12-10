package interactor

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/pgtest"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/deployment"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearth-flow/api/pkg/variable"
	"github.com/reearth/reearthx/appx"
	"github.com/reearth/reearthx/pgxx"
	"github.com/reearth/reearthx/rerror"
	"github.com/samber/lo"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// newTriggerTestRepos gives each test its own migrated Postgres database.
func newTriggerTestRepos(t *testing.T) *repo.Container {
	t.Helper()
	client := pgxx.NewClient(pgtest.Connect(t)(t))
	return &repo.Container{
		Trigger:     postgres.NewTrigger(client),
		Deployment:  postgres.NewDeployment(client),
		Transaction: client,
	}
}

func saveTestDeployment(t *testing.T, r *repo.Container, did id.DeploymentID, wid accountsid.WorkspaceID, workflowURL string) {
	t.Helper()
	require.NoError(t, r.Deployment.Save(context.Background(), deployment.New().ID(did).Workspace(wid).WorkflowURL(workflowURL).Version("v1").MustBuild()))
}

func saveTestTrigger(t *testing.T, r *repo.Container, b *trigger.Builder) {
	t.Helper()
	require.NoError(t, r.Trigger.Save(context.Background(), b.MustBuild()))
}

// Postgres keeps microseconds, so fixtures are truncated to compare equal after a round trip.
func testNow() time.Time {
	return time.Now().UTC().Truncate(time.Microsecond)
}

func TestTrigger_Create(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()

	testVars := []variable.Variable{
		{Key: "VAR_1", Type: parameter.TypeText, Value: "test_val_1"},
		{Key: "VAR_2", Type: parameter.TypeText, Value: "test_val_2"},
	}

	saveTestDeployment(t, repo, did, wid, "test.yaml")
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	param := interfaces.CreateTriggerParam{
		WorkspaceID:  wid,
		DeploymentID: did,
		Description:  "Daily trigger",
		EventSource:  "TIME_DRIVEN",
		TimeInterval: "EVERY_DAY",
		Enabled:      true,
		Variables:    testVars,
	}

	got, _, err := i.Create(ctx, param)
	assert.NoError(t, err)
	assert.NotNil(t, got)
	assert.Equal(t, wid, got.Workspace())
	assert.Equal(t, did, got.Deployment())
	assert.Equal(t, "Daily trigger", got.Description())
	assert.Equal(t, trigger.EventSourceTypeTimeDriven, got.EventSource())
	assert.Equal(t, trigger.TimeIntervalEveryDay, *got.TimeInterval())
	assert.True(t, got.Enabled())
	assert.Equal(t, variablesToSimpleMap(testVars), variablesToSimpleMap(got.Variables()))
	assert.False(t, got.CreatedAt().IsZero())
	assert.False(t, got.UpdatedAt().IsZero())
	assert.Nil(t, got.LastTriggered())

	param = interfaces.CreateTriggerParam{
		WorkspaceID:  wid,
		DeploymentID: did,
		Description:  "API trigger",
		EventSource:  "API_DRIVEN",
		Enabled:      false,
		Variables:    testVars,
	}

	got, token, err := i.Create(ctx, param)
	assert.NoError(t, err)
	assert.NotNil(t, got)
	assert.Equal(t, "API trigger", got.Description())
	assert.Equal(t, trigger.EventSourceTypeAPIDriven, got.EventSource())
	assert.True(t, got.VerifyAuthToken(token))
	assert.Equal(t, variablesToSimpleMap(testVars), variablesToSimpleMap(got.Variables()))
	assert.False(t, got.Enabled())
	assert.Nil(t, got.LastTriggered())

	stored, err := repo.Trigger.FindByID(ctx, got.ID())
	require.NoError(t, err)
	require.NotNil(t, stored.CreatedBy())
	assert.Equal(t, mockUser.ID(), *stored.CreatedBy(), "the signed-in caller is recorded as the creator")

	param.DeploymentID = id.NewDeploymentID()
	got, _, err = i.Create(ctx, param)
	assert.Error(t, err)
	assert.Nil(t, got)
}

func TestTrigger_Update(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	tid := id.NewTriggerID()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()
	newDid := id.NewDeploymentID()

	createdTime := testNow()
	lastTriggered := createdTime.Add(-1 * time.Hour)
	saveTestTrigger(t, repo, trigger.New().ID(tid).Workspace(wid).Deployment(did).
		Description("Original trigger").
		EventSource(trigger.EventSourceTypeTimeDriven).
		TimeInterval(trigger.TimeIntervalEveryDay).
		Enabled(true).
		Variables([]variable.Variable{{Key: "INIT_KEY", Type: parameter.TypeText, Value: "initial_value"}}).
		CreatedAt(createdTime).
		UpdatedAt(createdTime).
		LastTriggered(lastTriggered))

	saveTestDeployment(t, repo, did, wid, "test.yaml")
	saveTestDeployment(t, repo, newDid, wid, "test2.yaml")
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	// Test updating description and event source
	newDesc := "Updated trigger"
	updateVars := []variable.Variable{
		{Key: "NEW_VAR", Type: parameter.TypeText, Value: "updated"},
	}
	param := interfaces.UpdateTriggerParam{
		ID:          tid,
		Description: &newDesc,
		EventSource: "API_DRIVEN",
		Variables:   updateVars,
	}

	got, token, err := i.Update(ctx, param)
	assert.NoError(t, err)
	assert.Equal(t, "Updated trigger", got.Description())
	assert.Equal(t, trigger.EventSourceTypeAPIDriven, got.EventSource())
	assert.True(t, got.VerifyAuthToken(token), "a trigger switched to API-driven is given a token")
	assert.Empty(t, lo.FromPtr(got.TimeInterval()), "switching to API-driven clears the interval")
	assert.True(t, got.Enabled())
	assert.Equal(t, variablesToSimpleMap(updateVars), variablesToSimpleMap(got.Variables()))
	assert.True(t, createdTime.Equal(got.CreatedAt()))
	assert.True(t, got.UpdatedAt().After(createdTime))
	if assert.NotNil(t, got.LastTriggered()) {
		assert.True(t, lastTriggered.Equal(*got.LastTriggered()))
	}

	// Test updating deployment
	param = interfaces.UpdateTriggerParam{
		ID:           tid,
		DeploymentID: &newDid,
		EventSource:  "TIME_DRIVEN",
		TimeInterval: "EVERY_HOUR",
		Enabled:      lo.ToPtr(false),
		Variables:    nil,
	}

	got, _, err = i.Update(ctx, param)
	assert.NoError(t, err)
	assert.Equal(t, newDid, got.Deployment())
	assert.Equal(t, trigger.TimeIntervalEveryHour, *got.TimeInterval())
	assert.False(t, got.Enabled())
	assert.Equal(t, variablesToSimpleMap(updateVars), variablesToSimpleMap(got.Variables()))
	assert.True(t, createdTime.Equal(got.CreatedAt()))
	assert.True(t, got.UpdatedAt().After(createdTime))
	if assert.NotNil(t, got.LastTriggered()) {
		assert.True(t, lastTriggered.Equal(*got.LastTriggered()))
	}

	// Test updating with invalid trigger ID
	param.ID = id.NewTriggerID()
	param.Variables = updateVars
	got, _, err = i.Update(ctx, param)
	assert.Error(t, err)
	assert.Nil(t, got)

	// Test updating with invalid deployment ID
	invalidDid := id.NewDeploymentID()
	param.ID = tid
	param.DeploymentID = &invalidDid
	got, _, err = i.Update(ctx, param)
	assert.Error(t, err)
	assert.Nil(t, got)
}

func TestTrigger_Fetch(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	tid1 := id.NewTriggerID()
	tid2 := id.NewTriggerID()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()
	testVars := []variable.Variable{{Key: "FETCH_VAR", Type: parameter.TypeText, Value: "fetched_value"}}
	createdTime := testNow()
	lastTriggered := createdTime.Add(-30 * time.Minute)

	saveTestTrigger(t, repo, trigger.New().ID(tid1).Workspace(wid).Deployment(did).
		Description("Daily trigger").
		EventSource(trigger.EventSourceTypeTimeDriven).
		TimeInterval(trigger.TimeIntervalEveryDay).
		Enabled(true).
		Variables(testVars).
		CreatedAt(createdTime).
		UpdatedAt(createdTime).
		LastTriggered(lastTriggered))
	saveTestTrigger(t, repo, trigger.New().ID(tid2).Workspace(wid).Deployment(did).
		Description("API trigger").
		EventSource(trigger.EventSourceTypeAPIDriven).
		AuthTokenHash(trigger.HashAuthToken("token123")).
		Enabled(false).
		Variables(testVars).
		CreatedAt(createdTime).
		UpdatedAt(createdTime))
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	got, err := i.Fetch(ctx, []id.TriggerID{tid1, tid2})
	assert.NoError(t, err)
	assert.Equal(t, 2, len(got))

	// tid1
	assert.Equal(t, tid1, got[0].ID())
	assert.Equal(t, "Daily trigger", got[0].Description())
	assert.True(t, got[0].Enabled())
	vars0 := variablesToSimpleMap(got[0].Variables())
	assert.Equal(t, map[string]interface{}{"FETCH_VAR": "fetched_value"}, vars0)
	assert.True(t, createdTime.Equal(got[0].CreatedAt()))
	assert.True(t, createdTime.Equal(got[0].UpdatedAt()))
	if assert.NotNil(t, got[0].LastTriggered()) {
		assert.True(t, lastTriggered.Equal(*got[0].LastTriggered()))
	}

	// tid2
	assert.Equal(t, tid2, got[1].ID())
	assert.Equal(t, "API trigger", got[1].Description())
	assert.False(t, got[1].Enabled())
	vars1 := variablesToSimpleMap(got[1].Variables())
	assert.Equal(t, map[string]interface{}{"FETCH_VAR": "fetched_value"}, vars1)
	assert.True(t, createdTime.Equal(got[1].CreatedAt()))
	assert.True(t, createdTime.Equal(got[1].UpdatedAt()))
	assert.Nil(t, got[1].LastTriggered())
}

func TestTrigger_Delete(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	tid := id.NewTriggerID()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()

	saveTestTrigger(t, repo, trigger.New().ID(tid).Workspace(wid).Deployment(did).
		Description("Trigger to delete").
		EventSource(trigger.EventSourceTypeTimeDriven).
		TimeInterval(trigger.TimeIntervalEveryDay).
		Variables([]variable.Variable{{Key: "INIT_KEY", Type: parameter.TypeText, Value: "initial_value"}}))
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	err := i.Delete(ctx, tid)
	assert.NoError(t, err)

	_, err = repo.Trigger.FindByID(ctx, tid)
	assert.Error(t, err, "the deleted trigger is gone")

	err = i.Delete(ctx, id.NewTriggerID())
	assert.ErrorIs(t, err, rerror.ErrNotFound)
}

func TestTrigger_ExecuteAPITrigger_Disabled(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	tid := id.NewTriggerID()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()

	saveTestTrigger(t, repo, trigger.New().ID(tid).Workspace(wid).Deployment(did).
		Description("Disabled API trigger").
		EventSource(trigger.EventSourceTypeAPIDriven).
		AuthTokenHash(trigger.HashAuthToken("token123")).
		Enabled(false))
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	res, err := i.ExecuteAPITrigger(ctx, interfaces.ExecuteAPITriggerParam{
		AuthenticationToken: "token123",
		TriggerID:           tid,
		NotificationURL:     nil,
		Variables: map[string]interface{}{
			"FOO": "bar",
		},
	})

	assert.Error(t, err)
	assert.Nil(t, res)
	assert.Contains(t, err.Error(), "disabled")
}

func TestTrigger_ExecuteTimeDrivenTrigger_Disabled(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	repo := newTriggerTestRepos(t)

	tid := id.NewTriggerID()
	wid := accountsid.NewWorkspaceID()
	did := id.NewDeploymentID()

	saveTestTrigger(t, repo, trigger.New().ID(tid).Workspace(wid).Deployment(did).
		Description("Disabled time trigger").
		EventSource(trigger.EventSourceTypeTimeDriven).
		TimeInterval(trigger.TimeIntervalEveryDay).
		Enabled(false))
	gateway := &gateway.Container{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	job := NewJob(repo, gateway, mockPermissionCheckerTrue)
	i := NewTrigger(repo, gateway, job, mockPermissionCheckerTrue)

	res, err := i.ExecuteTimeDrivenTrigger(ctx, interfaces.ExecuteTimeDrivenTriggerParam{
		TriggerID: tid,
	})

	assert.Error(t, err)
	assert.Nil(t, res)
	assert.Contains(t, err.Error(), "disabled")
}

func variablesToSimpleMap(vars []variable.Variable) map[string]interface{} {
	if len(vars) == 0 {
		return nil
	}
	out := make(map[string]interface{}, len(vars))
	for _, v := range vars {
		out[v.Key] = v.Value
	}
	return out
}
