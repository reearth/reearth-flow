package trigger

import (
	"testing"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/id"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestTrigger_Authorize(t *testing.T) {
	t.Parallel()

	creator := accountsid.NewUserID()
	build := func(createdBy *UserID) *Trigger {
		return New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
			Description("d").EventSource(EventSourceTypeAPIDriven).CreatedBy(createdBy).MustBuild()
	}

	t.Run("valid token acts for the creator", func(t *testing.T) {
		t.Parallel()
		tr := build(&creator)
		token := tr.GenerateAuthToken()

		a, err := tr.Authorize(token)
		require.NoError(t, err)
		assert.False(t, a.IsZero())
		assert.Equal(t, creator, a.Creator())
	})

	t.Run("wrong token", func(t *testing.T) {
		t.Parallel()
		tr := build(&creator)
		tr.GenerateAuthToken()

		a, err := tr.Authorize("flow_trigger_wrong")
		assert.ErrorIs(t, err, ErrInvalidToken)
		assert.True(t, a.IsZero())
	})

	t.Run("no token set", func(t *testing.T) {
		t.Parallel()
		a, err := build(&creator).Authorize("")
		assert.ErrorIs(t, err, ErrInvalidToken)
		assert.True(t, a.IsZero())
	})

	t.Run("valid token without a creator", func(t *testing.T) {
		t.Parallel()
		tr := build(nil)
		token := tr.GenerateAuthToken()

		a, err := tr.Authorize(token)
		assert.ErrorIs(t, err, ErrNoCreator)
		assert.True(t, a.IsZero())
	})

	t.Run("a wrong token is refused before the missing creator", func(t *testing.T) {
		t.Parallel()
		tr := build(nil)
		tr.GenerateAuthToken()

		_, err := tr.Authorize("flow_trigger_wrong")
		assert.ErrorIs(t, err, ErrInvalidToken)
	})
}

func TestBuilder_CreatedBy(t *testing.T) {
	t.Parallel()

	uid := accountsid.NewUserID()
	tr := New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
		Description("d").EventSource(EventSourceTypeAPIDriven).CreatedBy(&uid).MustBuild()

	got := tr.CreatedBy()
	require.NotNil(t, got)
	assert.Equal(t, uid, *got)
	*got = accountsid.NewUserID()
	assert.Equal(t, uid, *tr.CreatedBy(), "the getter returns a copy")

	assert.Nil(t, New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
		Description("d").EventSource(EventSourceTypeAPIDriven).MustBuild().CreatedBy())
}
