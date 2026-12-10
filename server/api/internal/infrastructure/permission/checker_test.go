package permission

import (
	"context"
	"errors"
	"sync"
	"testing"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient/cerbos"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient/gqlerror"
	gqluser "github.com/reearth/reearth-accounts/server/pkg/gqlclient/user"
	gqlworkspace "github.com/reearth/reearth-accounts/server/pkg/gqlclient/workspace"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-accounts/server/pkg/role"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/servicetoken"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type fakeAccounts struct {
	me          *accountsuser.User
	listErr     error
	params      []cerbos.CheckPermissionParam
	subjects    []string
	list        workspace.List
	listedFor   []string
	mu          sync.Mutex
	findMeCalls int
	allowed     bool
}

func (f *fakeAccounts) client() *gqlclient.Client {
	return &gqlclient.Client{
		CerbosRepo:    fakeCerbos{f},
		WorkspaceRepo: fakeWorkspaces{f: f},
		UserRepo:      fakeUsers{f: f},
	}
}

func (f *fakeAccounts) cerbosCalls() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return len(f.params)
}

func (f *fakeAccounts) listCalls() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return len(f.listedFor)
}

type fakeCerbos struct{ f *fakeAccounts }

func (c fakeCerbos) CheckPermission(ctx context.Context, param cerbos.CheckPermissionParam) (*cerbos.CheckPermissionResult, error) {
	c.f.mu.Lock()
	defer c.f.mu.Unlock()
	c.f.params = append(c.f.params, param)
	subject, _ := servicetoken.SubjectFrom(ctx)
	c.f.subjects = append(c.f.subjects, subject.String())
	return &cerbos.CheckPermissionResult{Allowed: c.f.allowed}, nil
}

type fakeWorkspaces struct {
	gqlworkspace.WorkspaceRepo
	f *fakeAccounts
}

func (w fakeWorkspaces) FindByUser(_ context.Context, userID string) (workspace.List, error) {
	w.f.mu.Lock()
	defer w.f.mu.Unlock()
	w.f.listedFor = append(w.f.listedFor, userID)
	return w.f.list, w.f.listErr
}

type fakeUsers struct {
	gqluser.Repo
	f *fakeAccounts
}

func (u fakeUsers) FindMe(context.Context) (*accountsuser.User, error) {
	u.f.mu.Lock()
	defer u.f.mu.Unlock()
	u.f.findMeCalls++
	return u.f.me, nil
}

func newUser() *accountsuser.User {
	return accountsuser.New().NewID().Name("u").Email("u@example.com").MustBuild()
}

func workspaceWith(uid accountsid.UserID, r role.RoleType) *workspace.Workspace {
	return workspace.New().NewID().Alias("acme").
		Members(map[workspace.UserID]workspace.Member{uid: {Role: r}}).
		MustBuild()
}

func sessionRequest(u *accountsuser.User) context.Context {
	ctx := adapter.AttachPermissionVerdictMemo(context.Background())
	return adapter.AttachUser(adapter.AttachJWT(ctx, "user-token"), u)
}

func actingRequest(t *testing.T, creator accountsid.UserID) context.Context {
	t.Helper()
	tr := trigger.New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
		Description("d").EventSource(trigger.EventSourceTypeAPIDriven).CreatedBy(&creator).MustBuild()
	a, err := tr.Authorize(tr.GenerateAuthToken())
	require.NoError(t, err)
	return adapter.AttachActingUser(adapter.AttachPermissionVerdictMemo(context.Background()), a)
}

func TestChecker_Session_MemberIsAllowedWithTheWorkspaceAlias(t *testing.T) {
	u := newUser()
	ws := workspaceWith(u.ID(), role.RoleOwner)
	session := &fakeAccounts{allowed: true, list: workspace.List{ws}}
	c := NewChecker(session.client(), nil, "flow")

	allowed, err := c.CheckPermission(sessionRequest(u), "deployment", "any", ws.ID())

	require.NoError(t, err)
	assert.True(t, allowed)
	assert.Equal(t, []string{u.ID().String()}, session.listedFor, "the session user's own workspace list is read")
	require.Len(t, session.params, 1)
	require.NotNil(t, session.params[0].WorkspaceAlias)
	assert.Equal(t, "acme", *session.params[0].WorkspaceAlias)
	assert.Equal(t, []string{""}, session.subjects, "a session check names no act-as subject")
}

func TestChecker_Session_NonMemberIsDeniedWithoutAPermissionCheck(t *testing.T) {
	u := newUser()
	other := workspaceWith(accountsid.NewUserID(), role.RoleOwner)
	session := &fakeAccounts{allowed: true, list: workspace.List{workspaceWith(u.ID(), role.RoleOwner)}}
	c := NewChecker(session.client(), nil, "flow")

	allowed, err := c.CheckPermission(sessionRequest(u), "project", "read", other.ID())

	require.NoError(t, err)
	assert.False(t, allowed)
	assert.Zero(t, session.cerbosCalls(), "accounts is not asked about a workspace the caller is not in")
}

func TestChecker_NoWorkspaceAlias_WhenNoWorkspaceID(t *testing.T) {
	u := newUser()
	session := &fakeAccounts{allowed: true}
	c := NewChecker(session.client(), nil, "flow")

	allowed, err := c.CheckPermission(sessionRequest(u), "user", "read")
	require.NoError(t, err)
	assert.True(t, allowed)

	var zero accountsid.WorkspaceID
	_, err = c.CheckPermission(sessionRequest(u), "user", "read", zero)
	require.NoError(t, err)

	require.Len(t, session.params, 2)
	assert.Nil(t, session.params[0].WorkspaceAlias)
	assert.Nil(t, session.params[1].WorkspaceAlias)
	assert.Zero(t, session.listCalls(), "a workspace-agnostic check reads no workspace list")
}

func TestChecker_WorkspaceListErrorFailsClosed(t *testing.T) {
	u := newUser()
	session := &fakeAccounts{allowed: true, listErr: errors.New("accounts unavailable")}
	c := NewChecker(session.client(), nil, "flow")

	allowed, err := c.CheckPermission(sessionRequest(u), "deployment", "any", accountsid.NewWorkspaceID())

	require.Error(t, err)
	assert.False(t, allowed)
	assert.Zero(t, session.cerbosCalls())
}

func TestChecker_ReadsTheWorkspaceListOncePerRequest(t *testing.T) {
	u := newUser()
	ws := workspaceWith(u.ID(), role.RoleOwner)
	session := &fakeAccounts{allowed: true, list: workspace.List{ws}}
	c := NewChecker(session.client(), nil, "flow")

	ctx := sessionRequest(u)
	_, err := c.CheckPermission(ctx, "deployment", "any", ws.ID())
	require.NoError(t, err)
	_, err = c.CheckPermission(ctx, "project", "edit", ws.ID())
	require.NoError(t, err)
	assert.Equal(t, 1, session.listCalls())

	_, err = c.CheckPermission(sessionRequest(u), "project", "edit", ws.ID())
	require.NoError(t, err)
	assert.Equal(t, 2, session.listCalls(), "another request reads the list again")
}

func TestChecker_Session_TokenWithoutResolvedUserAsksAccountsWhoItIs(t *testing.T) {
	u := newUser()
	ws := workspaceWith(u.ID(), role.RoleReader)
	session := &fakeAccounts{allowed: true, list: workspace.List{ws}, me: u}
	c := NewChecker(session.client(), nil, "flow")
	ctx := adapter.AttachJWT(adapter.AttachPermissionVerdictMemo(context.Background()), "user-token")

	allowed, err := c.CheckPermission(ctx, "job", "read", ws.ID())

	require.NoError(t, err)
	assert.True(t, allowed)
	assert.Equal(t, 1, session.findMeCalls)
	assert.Equal(t, []string{u.ID().String()}, session.listedFor)
}

func TestChecker_Anonymous_KeepsNoUserTokenError(t *testing.T) {
	session := &fakeAccounts{allowed: true}
	c := NewChecker(session.client(), nil, "flow")

	_, err := c.CheckPermission(context.Background(), "job", "any")

	assert.ErrorIs(t, err, auth.ErrNoUserToken)
	assert.Zero(t, session.cerbosCalls())
}

func TestChecker_Acting_WithoutActingClientIsRefusedWithoutCallingAccounts(t *testing.T) {
	session := &fakeAccounts{allowed: true}
	c := NewChecker(session.client(), nil, "flow")

	allowed, err := c.CheckPermission(actingRequest(t, accountsid.NewUserID()), "job", "any", accountsid.NewWorkspaceID())

	assert.ErrorIs(t, err, gateway.ErrNoPrincipal)
	assert.False(t, allowed)
	assert.Zero(t, session.cerbosCalls())
	assert.Zero(t, session.listCalls())
}

func TestChecker_Acting_AsksTheActingClientForTheCreator(t *testing.T) {
	creator := accountsid.NewUserID()
	ws := workspaceWith(creator, role.RoleWriter)
	session := &fakeAccounts{allowed: true}
	acting := &fakeAccounts{allowed: true, list: workspace.List{ws}}
	c := NewChecker(session.client(), acting.client(), "flow")

	allowed, err := c.CheckPermission(actingRequest(t, creator), "job", "any", ws.ID())

	require.NoError(t, err)
	assert.True(t, allowed)
	assert.Equal(t, []string{creator.String()}, acting.listedFor)
	assert.Equal(t, []string{"user:" + creator.String()}, acting.subjects)
	assert.Zero(t, session.cerbosCalls()+session.listCalls(), "the session client is not used")
}

func TestChecker_Acting_CreatorWithoutTheRoleIsDenied(t *testing.T) {
	creator := accountsid.NewUserID()
	ws := workspaceWith(creator, role.RoleReader)
	acting := &fakeAccounts{allowed: true, list: workspace.List{ws}}
	c := NewChecker((&fakeAccounts{}).client(), acting.client(), "flow")

	allowed, err := c.CheckPermission(actingRequest(t, creator), "job", "any", ws.ID())

	require.NoError(t, err)
	assert.False(t, allowed)
}

func TestChecker_Acting_AccountsRefusalMeansNoPrincipal(t *testing.T) {
	t.Parallel()

	acting := &fakeAccounts{allowed: true, listErr: gqlerror.ErrUnauthorized}
	c := NewChecker((&fakeAccounts{}).client(), acting.client(), "flow")

	allowed, err := c.CheckPermission(actingRequest(t, accountsid.NewUserID()), "job", "any", accountsid.NewWorkspaceID())

	assert.ErrorIs(t, err, gateway.ErrNoPrincipal)
	assert.False(t, allowed)
	assert.Zero(t, acting.cerbosCalls())
}

func TestChecker_Session_AccountsRefusalStaysUnauthorized(t *testing.T) {
	t.Parallel()

	session := &fakeAccounts{allowed: true, listErr: gqlerror.ErrUnauthorized}
	c := NewChecker(session.client(), nil, "flow")

	_, err := c.CheckPermission(sessionRequest(newUser()), "job", "any", accountsid.NewWorkspaceID())

	assert.ErrorIs(t, err, gqlerror.ErrUnauthorized)
	assert.NotErrorIs(t, err, gateway.ErrNoPrincipal)
}

func TestChecker_SessionAndActingTogetherFailClosed(t *testing.T) {
	u := newUser()
	session := &fakeAccounts{allowed: true}
	acting := &fakeAccounts{allowed: true}
	c := NewChecker(session.client(), acting.client(), "flow")
	ctx := adapter.AttachUser(adapter.AttachJWT(actingRequest(t, u.ID()), "user-token"), u)

	allowed, err := c.CheckPermission(ctx, "job", "any")

	require.Error(t, err)
	assert.False(t, allowed)
	assert.Zero(t, session.cerbosCalls()+acting.cerbosCalls())
}
