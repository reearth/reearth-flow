package permission

import (
	"context"
	"errors"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient/cerbos"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient/gqlerror"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsworkspace "github.com/reearth/reearth-accounts/server/pkg/workspace"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/servicetoken"
)

var errAmbiguousPrincipal = errors.New("permission: request has both a session user and an acting user")

type checker struct {
	session *gqlclient.Client
	acting  *gqlclient.Client
	service string
}

// NewChecker returns a checker that asks accounts as the request's session
// user through session, or as its acting user through acting. A nil acting
// refuses every acting user with gateway.ErrNoPrincipal.
func NewChecker(session, acting *gqlclient.Client, service string) gateway.PermissionChecker {
	return &checker{session: session, acting: acting, service: service}
}

type principalKind string

const (
	sessionPrincipal principalKind = "session"
	actingPrincipal  principalKind = "acting"
)

type principal struct {
	ctx      context.Context
	accounts *gqlclient.Client
	kind     principalKind
	user     accountsid.UserID
}

func (p principal) key() string {
	return string(p.kind) + ":" + p.user.String()
}

// accountsError turns accounts' 401 for an acting user into gateway.ErrNoPrincipal.
// Accounts answers 401 when the user is deleted or the client may not act for users.
func (p principal) accountsError(ctx context.Context, err error) error {
	if p.kind == actingPrincipal && errors.Is(err, gqlerror.ErrUnauthorized) {
		log.Warnfc(ctx, "permission: accounts refused to act for user %s", p.user)
		return gateway.ErrNoPrincipal
	}
	return err
}

func (c *checker) callerFor(ctx context.Context) (principal, error) {
	actingUser, acting := adapter.ActingUser(ctx)
	session := auth.HasUserToken(ctx)
	switch {
	case acting && (session || adapter.User(ctx) != nil):
		return principal{}, errAmbiguousPrincipal
	case acting:
		if c.acting == nil {
			return principal{}, gateway.ErrNoPrincipal
		}
		subject, err := servicetoken.User(actingUser.String())
		if err != nil {
			return principal{}, err
		}
		return principal{kind: actingPrincipal, user: actingUser, ctx: servicetoken.WithSubject(ctx, subject), accounts: c.acting}, nil
	case session:
		user, err := c.sessionUser(ctx)
		if err != nil {
			return principal{}, err
		}
		return principal{kind: sessionPrincipal, user: user, ctx: ctx, accounts: c.session}, nil
	default:
		return principal{}, auth.ErrNoUserToken
	}
}

// sessionUser asks accounts who the token belongs to when the request carries
// no resolved user, as a websocket operation does.
func (c *checker) sessionUser(ctx context.Context) (accountsid.UserID, error) {
	if u := adapter.User(ctx); u != nil {
		return u.ID(), nil
	}
	me, err := c.session.UserRepo.FindMe(ctx)
	if err != nil {
		return accountsid.UserID{}, err
	}
	if me == nil {
		return accountsid.UserID{}, gateway.ErrNoPrincipal
	}
	return me.ID(), nil
}

func (c *checker) CheckPermission(ctx context.Context, resource string, action string, workspaceID ...accountsid.WorkspaceID) (bool, error) {
	p, err := c.callerFor(ctx)
	if err != nil {
		return false, err
	}

	param := cerbos.CheckPermissionParam{
		Service:  c.service,
		Resource: resource,
		Action:   action,
	}

	var role string
	scoped := len(workspaceID) > 0 && !workspaceID[0].IsNil()
	if scoped {
		wsID := workspaceID[0]
		ws, err := c.workspaceOf(ctx, p, wsID)
		if err != nil {
			return false, p.accountsError(ctx, err)
		}
		if ws == nil {
			log.Warnfc(ctx, "permission: workspace %s is not in the caller's workspace list; denying %s/%s", wsID, resource, action)
			return false, nil
		}
		role = string(ws.Members().UserRole(p.user))
		if role == "" {
			log.Warnfc(ctx, "permission: no role for the caller in workspace %s; denying %s/%s", wsID, resource, action)
			return false, nil
		}
		alias := ws.Alias()
		param.WorkspaceAlias = &alias
	}

	result, err := p.accounts.CerbosRepo.CheckPermission(p.ctx, param)
	if err != nil {
		return false, p.accountsError(ctx, err)
	}
	if !result.Allowed {
		return false, nil
	}

	// Accounts still unions each user's stale global roles into every check, so the
	// workspace role decides too (TODO: drop once reearth-accounts#266 lands).
	if scoped && !roleAllows(resource, action, role) {
		log.Warnfc(ctx, "permission: workspace role %q does not allow %s/%s in workspace %s", role, resource, action, workspaceID[0])
		return false, nil
	}
	return true, nil
}

// workspaceOf finds wsID in the principal's own workspace list, which accounts
// returns with members to a session user and to a client acting for that user
// alike. It returns nil when the principal is not in the workspace.
func (c *checker) workspaceOf(ctx context.Context, p principal, wsID accountsid.WorkspaceID) (*accountsworkspace.Workspace, error) {
	list, err := adapter.PermissionVerdicts(ctx).Memberships(ctx, p.key(), func() (accountsworkspace.List, error) {
		return p.accounts.WorkspaceRepo.FindByUser(p.ctx, p.user.String())
	})
	if err != nil {
		return nil, err
	}
	for _, ws := range list {
		if ws != nil && ws.ID() == wsID {
			return ws, nil
		}
	}
	return nil, nil
}
