package adapter

import (
	"context"
	"sync"

	accountsworkspace "github.com/reearth/reearth-accounts/server/pkg/workspace"
)

type permissionVerdictMemoKey struct{}

type permissionVerdictEntry struct {
	user      string
	resource  string
	action    string
	workspace string
}

// PermissionVerdictMemo memoizes permission-check verdicts and each principal's
// workspace list for one request. Attach a fresh one per request with
// AttachPermissionVerdictMemo, and never keep one on a long-lived struct.
type PermissionVerdictMemo struct {
	entries     map[permissionVerdictEntry]bool
	memberships map[string]*membershipLoad
	mu          sync.Mutex
}

type membershipLoad struct {
	err  error
	done chan struct{}
	list accountsworkspace.List
}

func AttachPermissionVerdictMemo(ctx context.Context) context.Context {
	return context.WithValue(ctx, permissionVerdictMemoKey{}, &PermissionVerdictMemo{
		entries:     make(map[permissionVerdictEntry]bool),
		memberships: make(map[string]*membershipLoad),
	})
}

func PermissionVerdicts(ctx context.Context) *PermissionVerdictMemo {
	m, _ := ctx.Value(permissionVerdictMemoKey{}).(*PermissionVerdictMemo)
	return m
}

// Get reports a memoized verdict for the given key, if any. A nil receiver
// (memo not attached to the request) always misses.
func (m *PermissionVerdictMemo) Get(user, resource, action, workspace string) (allowed, ok bool) {
	if m == nil {
		return false, false
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	allowed, ok = m.entries[permissionVerdictEntry{user: user, resource: resource, action: action, workspace: workspace}]
	return allowed, ok
}

// Set stores a verdict — allow or deny, either is a real answer from the
// checker and safe to reuse within the operation. Callers must never call
// this for an error result: the checker failing to reach a verdict is not
// itself a verdict, and the next attempt might succeed.
func (m *PermissionVerdictMemo) Set(user, resource, action, workspace string, allowed bool) {
	if m == nil {
		return
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	m.entries[permissionVerdictEntry{user: user, resource: resource, action: action, workspace: workspace}] = allowed
}

// Memberships returns principal's workspace list, calling load at most once per
// principal per request and sharing an in-flight load with concurrent callers.
// A failed load is not kept, and a nil receiver calls load every time.
func (m *PermissionVerdictMemo) Memberships(ctx context.Context, principal string, load func() (accountsworkspace.List, error)) (accountsworkspace.List, error) {
	if m == nil {
		return load()
	}
	m.mu.Lock()
	l, ok := m.memberships[principal]
	if !ok {
		l = &membershipLoad{done: make(chan struct{})}
		m.memberships[principal] = l
	}
	m.mu.Unlock()

	if ok {
		select {
		case <-l.done:
			return l.list, l.err
		case <-ctx.Done():
			return nil, ctx.Err()
		}
	}

	l.list, l.err = load()
	if l.err != nil {
		m.mu.Lock()
		delete(m.memberships, principal)
		m.mu.Unlock()
	}
	close(l.done)
	return l.list, l.err
}
