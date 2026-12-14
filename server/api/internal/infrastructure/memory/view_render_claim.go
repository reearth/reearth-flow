package memory

import (
	"context"
	"sync"
	"time"

	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
)

type ViewRenderClaim struct {
	claims map[repo.ViewKey]viewRenderClaim
	now    func() time.Time
	mu     sync.Mutex
}

type viewRenderClaim struct {
	repo.RenderClaim
	holder string
}

var _ repo.ViewRenderClaim = (*ViewRenderClaim)(nil)

func NewViewRenderClaim() *ViewRenderClaim {
	return &ViewRenderClaim{claims: map[repo.ViewKey]viewRenderClaim{}, now: time.Now}
}

func (r *ViewRenderClaim) Claim(_ context.Context, view repo.ViewKey, holder string, lifetime time.Duration) (bool, error) {
	r.mu.Lock()
	defer r.mu.Unlock()
	now := r.now()
	if c, ok := r.claims[view]; ok && c.ExpiresAt.After(now) {
		return false, nil
	}
	r.claims[view] = viewRenderClaim{
		holder:      holder,
		RenderClaim: repo.RenderClaim{StartedAt: now, ExpiresAt: now.Add(lifetime)},
	}
	return true, nil
}

func (r *ViewRenderClaim) FindLive(_ context.Context, view repo.ViewKey) (*repo.RenderClaim, error) {
	r.mu.Lock()
	defer r.mu.Unlock()
	c, ok := r.claims[view]
	if !ok || !c.ExpiresAt.After(r.now()) {
		return nil, nil
	}
	claim := c.RenderClaim
	return &claim, nil
}

func (r *ViewRenderClaim) Release(_ context.Context, view repo.ViewKey, holder string) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if c, ok := r.claims[view]; ok && c.holder == holder {
		delete(r.claims, view)
	}
	return nil
}
