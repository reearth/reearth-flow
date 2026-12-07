package permission

import "github.com/reearth/reearth-flow/api/internal/rbac"

// selfRole is granted to any authenticated member acting on their own behalf,
// so a rule naming it is satisfied by any member regardless of workspace role.
const selfRole = "self"

// roleAllows reports whether a caller holding workspaceRole in the target
// workspace satisfies the policy rule for resource/action.
//
// It reads the same rbac.DefineResources() the Cerbos policies are generated
// from, and evaluates the principal the accounts service will send once the
// stale global roles are stripped: the workspace role plus self, with no
// global roles unioned in.
func roleAllows(resource, action, workspaceRole string) bool {
	for _, r := range rbac.DefineResources() {
		if r.Resource != resource {
			continue
		}
		rule, ok := r.Actions[action]
		if !ok {
			return false // an action with no rule is denied for everyone
		}
		for _, granted := range rule.Roles {
			if granted == selfRole || granted == workspaceRole {
				return true
			}
		}
		return false
	}
	return false
}
