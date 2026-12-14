package gqlmodel

import (
	"testing"

	"github.com/reearth/reearth-accounts/server/pkg/role"
	accountsworkspace "github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/stretchr/testify/assert"
)

func newTestWorkspace(t *testing.T, photoURL string) *accountsworkspace.Workspace {
	t.Helper()

	return accountsworkspace.New().
		NewID().
		Name("Test Workspace").
		Alias("test-workspace").
		Metadata(accountsworkspace.MetadataFrom("", "", "", "", photoURL)).
		MustBuild()
}

func TestToWorkspace(t *testing.T) {
	t.Parallel()

	t.Run("exposes the photo URL", func(t *testing.T) {
		t.Parallel()

		ws := ToWorkspace(newTestWorkspace(t, "https://example.com/photo.png"))

		assert.NotNil(t, ws.Metadata)
		assert.Equal(t, "https://example.com/photo.png", *ws.Metadata.PhotoURL)
	})

	t.Run("leaves the photo URL nil when unset", func(t *testing.T) {
		t.Parallel()

		ws := ToWorkspace(newTestWorkspace(t, ""))

		assert.NotNil(t, ws.Metadata)
		assert.Nil(t, ws.Metadata.PhotoURL)
	})
}

func TestFromRole(t *testing.T) {
	assert.Equal(t, role.RoleOwner, FromRole(RoleOwner))
	assert.Equal(t, role.RoleMaintainer, FromRole(RoleMaintainer))
	assert.Equal(t, role.RoleWriter, FromRole(RoleWriter))
	assert.Equal(t, role.RoleReader, FromRole(RoleReader))
	assert.Equal(t, role.RoleType(""), FromRole("unknown"))
}
