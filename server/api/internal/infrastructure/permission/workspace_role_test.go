package permission

import (
	"testing"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-accounts/server/pkg/role"
	"github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func checkAs(t *testing.T, r role.RoleType, cerbosAllows bool, resource, action string) bool {
	t.Helper()
	u := newUser()
	ws := workspaceWith(u.ID(), r)
	session := &fakeAccounts{allowed: cerbosAllows, list: workspace.List{ws}}
	allowed, err := NewChecker(session.client(), nil, "flow").CheckPermission(sessionRequest(u), resource, action, ws.ID())
	require.NoError(t, err)
	return allowed
}

func TestChecker_ReaderDeniedEvenWhenCerbosAllows(t *testing.T) {
	assert.False(t, checkAs(t, role.RoleReader, true, "deployment", "any"))
}

func TestChecker_ReaderStillAllowedOnReadOnlyActions(t *testing.T) {
	assert.True(t, checkAs(t, role.RoleReader, true, "project", "read"))
}

func TestChecker_WriterAllowedOnContentActions(t *testing.T) {
	assert.True(t, checkAs(t, role.RoleWriter, true, "job", "any"))
}

func TestChecker_WriterDeniedDeploymentWrites(t *testing.T) {
	assert.False(t, checkAs(t, role.RoleWriter, true, "deployment", "any"))
}

func TestChecker_DeniedByCerbosStaysDenied(t *testing.T) {
	assert.False(t, checkAs(t, role.RoleOwner, false, "deployment", "any"))
}

func TestChecker_ListedWorkspaceWithoutTheCallersRoleIsDenied(t *testing.T) {
	u := newUser()
	for name, ws := range map[string]*workspace.Workspace{
		"no members":      workspace.New().NewID().Alias("acme").MustBuild(),
		"other members":   workspaceWith(accountsid.NewUserID(), role.RoleOwner),
		"caller has none": workspaceWith(u.ID(), ""),
	} {
		session := &fakeAccounts{allowed: true, list: workspace.List{ws}}
		allowed, err := NewChecker(session.client(), nil, "flow").CheckPermission(sessionRequest(u), "project", "read", ws.ID())
		require.NoError(t, err, name)
		assert.False(t, allowed, name)
		assert.Zero(t, session.cerbosCalls(), name)
	}
}
