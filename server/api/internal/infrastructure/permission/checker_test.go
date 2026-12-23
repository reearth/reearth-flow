package permission

import (
	"context"
	"errors"
	"sync"
	"sync/atomic"
	"testing"
	"testing/synctest"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient/cerbos"
	gqlworkspace "github.com/reearth/reearth-accounts/server/pkg/gqlclient/workspace"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func signedIn() context.Context {
	return adapter.AttachJWT(context.Background(), "user-token")
}

type fakeCerbosRepo struct {
	gotParam cerbos.CheckPermissionParam
	result   *cerbos.CheckPermissionResult
	err      error
}

func (f *fakeCerbosRepo) CheckPermission(_ context.Context, param cerbos.CheckPermissionParam) (*cerbos.CheckPermissionResult, error) {
	f.gotParam = param
	return f.result, f.err
}

// embedding the interface satisfies the full method set; we override only FindByID.
type fakeWorkspaceRepo struct {
	gqlworkspace.WorkspaceRepo
	ws  *workspace.Workspace
	err error
}

func (f *fakeWorkspaceRepo) FindByID(_ context.Context, _ string) (*workspace.Workspace, error) {
	return f.ws, f.err
}

// countingWorkspaceRepo counts FindByID calls to pin the checker's use of the
// alias cache; bypassing the cache in resolveAlias would make this go RED.
type countingWorkspaceRepo struct {
	gqlworkspace.WorkspaceRepo
	ws    *workspace.Workspace
	calls int32
}

func (f *countingWorkspaceRepo) FindByID(_ context.Context, _ string) (*workspace.Workspace, error) {
	atomic.AddInt32(&f.calls, 1)
	return f.ws, nil
}

func TestChecker_SendsWorkspaceAlias_WhenWorkspaceIDProvided(t *testing.T) {
	cer := &fakeCerbosRepo{result: &cerbos.CheckPermissionResult{Allowed: true}}
	ws := workspace.New().NewID().Alias("acme").MustBuild()
	c := NewChecker(cer, &fakeWorkspaceRepo{ws: ws}, "flow")

	allowed, err := c.CheckPermission(signedIn(), "deployment", "any", ws.ID())

	require.NoError(t, err)
	assert.True(t, allowed)
	require.NotNil(t, cer.gotParam.WorkspaceAlias, "alias must be sent to the Account API")
	assert.Equal(t, "acme", *cer.gotParam.WorkspaceAlias)
}

func TestChecker_NoWorkspaceAlias_WhenNoWorkspaceID(t *testing.T) {
	cer := &fakeCerbosRepo{result: &cerbos.CheckPermissionResult{Allowed: true}}
	c := NewChecker(cer, &fakeWorkspaceRepo{}, "flow")

	_, err := c.CheckPermission(signedIn(), "user", "read")

	require.NoError(t, err)
	assert.Nil(t, cer.gotParam.WorkspaceAlias, "workspace-agnostic checks must not send an alias")
}

func TestChecker_NoWorkspaceAlias_WhenWorkspaceIDNil(t *testing.T) {
	cer := &fakeCerbosRepo{result: &cerbos.CheckPermissionResult{Allowed: true}}
	c := NewChecker(cer, &fakeWorkspaceRepo{}, "flow")

	var zero accountsid.WorkspaceID
	_, err := c.CheckPermission(signedIn(), "deployment", "any", zero)

	require.NoError(t, err)
	assert.Nil(t, cer.gotParam.WorkspaceAlias)
}

func TestChecker_PropagatesWorkspaceLookupError(t *testing.T) {
	cer := &fakeCerbosRepo{result: &cerbos.CheckPermissionResult{Allowed: true}}
	ws := workspace.New().NewID().Alias("acme").MustBuild()
	c := NewChecker(cer, &fakeWorkspaceRepo{err: errors.New("boom")}, "flow")

	allowed, err := c.CheckPermission(signedIn(), "deployment", "any", ws.ID())

	require.Error(t, err, "workspace lookup failure must fail closed (no allow)")
	assert.False(t, allowed)
}

func TestChecker_CheckPermission_SecondCallSameWorkspace_MakesNoAdditionalWorkspaceLookup(t *testing.T) {
	cer := &fakeCerbosRepo{result: &cerbos.CheckPermissionResult{Allowed: true}}
	ws := workspace.New().NewID().Alias("acme").MustBuild()
	wsRepo := &countingWorkspaceRepo{ws: ws}
	c := NewChecker(cer, wsRepo, "flow")

	_, err := c.CheckPermission(signedIn(), "deployment", "any", ws.ID())
	require.NoError(t, err)

	_, err = c.CheckPermission(signedIn(), "project", "edit", ws.ID())
	require.NoError(t, err)

	assert.Equal(t, int32(1), atomic.LoadInt32(&wsRepo.calls), "second CheckPermission for the same workspace must reuse the cached alias")
}

type allowAllCerbosRepo struct{}

func (allowAllCerbosRepo) CheckPermission(context.Context, cerbos.CheckPermissionParam) (*cerbos.CheckPermissionResult, error) {
	return &cerbos.CheckPermissionResult{Allowed: true}, nil
}

// slowRefusalWorkspaceRepo answers a request signed in as signedIn. It refuses
// any other, but only once release is closed.
type slowRefusalWorkspaceRepo struct {
	gqlworkspace.WorkspaceRepo
	ws      *workspace.Workspace
	release chan struct{}
}

func (r *slowRefusalWorkspaceRepo) FindByID(ctx context.Context, _ string) (*workspace.Workspace, error) {
	if ctx.Err() == nil && adapter.JWT(ctx) == adapter.JWT(signedIn()) {
		return r.ws, nil
	}
	<-r.release
	return nil, errors.New("refused")
}

func TestChecker_AMembersCheckIsNotRefusedByAConcurrentRefusal(t *testing.T) {
	t.Parallel()

	tests := []struct {
		refused func() context.Context
		name    string
	}{
		{name: "without a token", refused: context.Background},
		{name: "of a user accounts refuses", refused: func() context.Context {
			return adapter.AttachJWT(context.Background(), "other-token")
		}},
		{name: "whose request was cancelled", refused: func() context.Context {
			ctx, cancel := context.WithCancel(signedIn())
			cancel()
			return ctx
		}},
	}

	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			t.Parallel()

			// The checker's cache runs a goroutine that never ends, which a synctest
			// bubble would wait for, so it is made outside.
			ws := workspace.New().NewID().Alias("acme").MustBuild()
			repo := &slowRefusalWorkspaceRepo{ws: ws}
			c := NewChecker(allowAllCerbosRepo{}, repo, "flow")

			synctest.Test(t, func(t *testing.T) {
				repo.release = make(chan struct{})
				var wg sync.WaitGroup
				var refusedErr, memberErr error
				var memberAllowed bool

				wg.Go(func() {
					_, refusedErr = c.CheckPermission(tc.refused(), "job", "read", ws.ID())
				})
				synctest.Wait()
				wg.Go(func() {
					memberAllowed, memberErr = c.CheckPermission(signedIn(), "job", "read", ws.ID())
				})
				synctest.Wait()
				close(repo.release)
				wg.Wait()

				assert.Error(t, refusedErr)
				require.NoError(t, memberErr)
				assert.True(t, memberAllowed)
			})
		})
	}
}

type countingCerbosRepo struct {
	calls int32
}

func (f *countingCerbosRepo) CheckPermission(context.Context, cerbos.CheckPermissionParam) (*cerbos.CheckPermissionResult, error) {
	atomic.AddInt32(&f.calls, 1)
	return &cerbos.CheckPermissionResult{Allowed: true}, nil
}

func actingAuthority(t *testing.T, workspaceID accountsid.WorkspaceID) trigger.Authority {
	t.Helper()
	creator := accountsid.NewUserID()
	tr := trigger.New().NewID().Workspace(workspaceID).Deployment(id.NewDeploymentID()).
		Description("d").EventSource(trigger.EventSourceTypeAPIDriven).CreatedBy(&creator).MustBuild()
	a, err := tr.Authorize(tr.GenerateAuthToken())
	require.NoError(t, err)
	return a
}

func TestChecker_ActingUserWithoutSession_IsRefusedWithoutCallingAccounts(t *testing.T) {
	t.Parallel()

	ws := workspace.New().NewID().Alias("acme").MustBuild()
	cer := &countingCerbosRepo{}
	workspaces := &countingWorkspaceRepo{ws: ws}
	c := NewChecker(cer, workspaces, "flow")
	ctx := adapter.AttachActingUser(context.Background(), actingAuthority(t, ws.ID()))

	allowed, err := c.CheckPermission(ctx, "job", "any", ws.ID())

	assert.ErrorIs(t, err, gateway.ErrNoPrincipal)
	assert.False(t, allowed)
	assert.Zero(t, atomic.LoadInt32(&cer.calls), "no permission check is sent to accounts")
	assert.Zero(t, atomic.LoadInt32(&workspaces.calls), "no workspace is read from accounts")
}

func TestChecker_AnonymousWithoutActingUser_KeepsNoUserTokenError(t *testing.T) {
	t.Parallel()

	c := NewChecker(&countingCerbosRepo{}, &countingWorkspaceRepo{}, "flow")

	_, err := c.CheckPermission(context.Background(), "job", "any")

	assert.ErrorIs(t, err, auth.ErrNoUserToken)
}
