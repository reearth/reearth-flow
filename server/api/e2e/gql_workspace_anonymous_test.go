package e2e

import (
	"encoding/json"
	"fmt"
	"net/http"
	"testing"

	usermockrepo "github.com/reearth/reearth-accounts/server/pkg/gqlclient/user/mockrepo"
	workspacemockrepo "github.com/reearth/reearth-accounts/server/pkg/gqlclient/workspace/mockrepo"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	accountsworkspace "github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/reearth/reearth-flow/api/internal/app/config"
	"github.com/reearth/reearth-flow/api/internal/testutil/factory"
	"github.com/stretchr/testify/require"
	"go.uber.org/mock/gomock"
)

func TestWorkspaceNode_AccountsReadNeedsUserToken(t *testing.T) {
	w := factory.NewWorkspace(func(b *accountsworkspace.Builder) { b.Name("acme") })
	query, err := json.Marshal(GraphQLRequest{
		Query: fmt.Sprintf(`query { node(id: %q, type: WORKSPACE) { ... on Workspace { id name } } }`, w.ID()),
	})
	require.NoError(t, err)
	cfg := &config.Config{Origins: []string{"https://example.com"}, AuthSrv: config.AuthSrvConfig{Disabled: true}}

	t.Run("signed in", func(t *testing.T) {
		ctrl := gomock.NewController(t)
		users := usermockrepo.NewMockRepo(ctrl)
		workspaces := workspacemockrepo.NewMockWorkspaceRepo(ctrl)
		users.EXPECT().FindMe(gomock.Any()).Return(factory.NewUser(func(*accountsuser.Builder) {}), nil)
		workspaces.EXPECT().FindByIDs(gomock.Any(), []string{w.ID().String()}).Return(accountsworkspace.List{w}, nil).Times(1)
		e, _ := StartGQLServer(t, cfg, false, true, &TestMocks{UserRepo: users, WorkspaceRepo: workspaces})

		e.POST("/api/graphql").
			WithHeader("authorization", "Bearer test").
			WithHeader("Content-Type", "application/json").
			WithBytes(query).Expect().Status(http.StatusOK).JSON().Object().
			Value("data").Object().Value("node").Object().Value("name").String().IsEqual("acme")
	})

	t.Run("without a token, accounts is not asked", func(t *testing.T) {
		ctrl := gomock.NewController(t)
		users := usermockrepo.NewMockRepo(ctrl)
		workspaces := workspacemockrepo.NewMockWorkspaceRepo(ctrl)
		users.EXPECT().FindMe(gomock.Any()).Return(nil, nil).AnyTimes()
		e, _ := StartGQLServer(t, cfg, false, true, &TestMocks{UserRepo: users, WorkspaceRepo: workspaces})

		e.POST("/api/graphql").
			WithHeader("Content-Type", "application/json").
			WithBytes(query).Expect().Status(http.StatusOK).JSON().Object().
			Value("data").Object().Value("node").IsNull()
	})
}
