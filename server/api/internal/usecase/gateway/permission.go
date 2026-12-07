package gateway

import (
	"context"
	"errors"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
)

type PermissionChecker interface {
	CheckPermission(ctx context.Context, resource string, action string, workspaceID ...accountsid.WorkspaceID) (bool, error)
}

// ErrNoPrincipal means the request carries nobody accounts can decide for.
var ErrNoPrincipal = errors.New("permission: request has no principal")
