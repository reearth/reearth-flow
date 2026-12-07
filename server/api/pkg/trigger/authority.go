package trigger

import "errors"

var (
	ErrInvalidToken = errors.New("trigger: invalid auth token")
	ErrNoCreator    = errors.New("trigger: no creator recorded, so its token cannot act for anyone")
)

// Authority is proof that a caller presented a trigger's token.
type Authority struct {
	trigger   ID
	workspace WorkspaceID
	creator   UserID
}

// Authorize checks token against the trigger's and returns the authority to
// act for the trigger's creator.
func (t *Trigger) Authorize(token string) (Authority, error) {
	if !t.VerifyAuthToken(token) {
		return Authority{}, ErrInvalidToken
	}
	if t.createdBy == nil {
		return Authority{}, ErrNoCreator
	}
	return Authority{trigger: t.id, workspace: t.workspaceId, creator: *t.createdBy}, nil
}

func (a Authority) Trigger() ID {
	return a.trigger
}

func (a Authority) Workspace() WorkspaceID {
	return a.workspace
}

func (a Authority) Creator() UserID {
	return a.creator
}

func (a Authority) IsZero() bool {
	return a.creator.IsNil()
}
