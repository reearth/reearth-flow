package auth

import (
	"context"
	"errors"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	gqlworkspace "github.com/reearth/reearth-accounts/server/pkg/gqlclient/workspace"
	accountsworkspace "github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/reearth/reearth-flow/api/internal/adapter"
)

// ErrNoUserToken is returned instead of asking accounts something it answers
// only for a signed-in user.
var ErrNoUserToken = errors.New("accounts: request carries no user token")

// userToken is the token DynamicAuthTransport sends to accounts, or "" when
// the request goes out anonymous.
//
// TODO: drop the AuthInfo fallback once the legacy auth middleware is gone.
func userToken(ctx context.Context) string {
	if token := adapter.JWT(ctx); token != "" {
		return token
	}
	if authInfo := adapter.TempAuthInfo(ctx); authInfo != nil {
		return authInfo.Token
	}
	return ""
}

// HasUserToken reports whether a request made with ctx reaches accounts as a
// signed-in user.
func HasUserToken(ctx context.Context) bool {
	return userToken(ctx) != ""
}

// RequireUserToken returns c with the workspace reads refused locally when the
// context carries no user token, so they are never sent to accounts anonymous.
func RequireUserToken(c *gqlclient.Client) *gqlclient.Client {
	return &gqlclient.Client{
		CerbosRepo:    c.CerbosRepo,
		UserRepo:      c.UserRepo,
		WorkspaceRepo: userTokenWorkspaces{c.WorkspaceRepo},
	}
}

type userTokenWorkspaces struct {
	gqlworkspace.WorkspaceRepo
}

func (w userTokenWorkspaces) FindByID(ctx context.Context, id string) (*accountsworkspace.Workspace, error) {
	if !HasUserToken(ctx) {
		return nil, ErrNoUserToken
	}
	return w.WorkspaceRepo.FindByID(ctx, id)
}

func (w userTokenWorkspaces) FindByIDs(ctx context.Context, ids []string) (accountsworkspace.List, error) {
	if !HasUserToken(ctx) {
		return nil, ErrNoUserToken
	}
	return w.WorkspaceRepo.FindByIDs(ctx, ids)
}

func (w userTokenWorkspaces) FindByAlias(ctx context.Context, alias string) (*accountsworkspace.Workspace, error) {
	if !HasUserToken(ctx) {
		return nil, ErrNoUserToken
	}
	return w.WorkspaceRepo.FindByAlias(ctx, alias)
}
