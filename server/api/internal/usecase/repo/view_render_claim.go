package repo

import (
	"context"
	"time"

	"github.com/reearth/reearth-flow/api/pkg/id"
)

// ViewKey names one intermediate-data view: a view key is unique only within
// its job's port file.
type ViewKey struct {
	FileID string
	Key    string
	JobID  id.JobID
}

// RenderClaim is a live claim on a view's render.
type RenderClaim struct {
	StartedAt time.Time
	ExpiresAt time.Time
}

// ViewRenderClaim records which views are being rendered, across every API
// instance, so a request for a view already being rendered can wait for that
// render instead of starting another.
type ViewRenderClaim interface {
	// Claim takes the view for holder until lifetime has passed and reports
	// whether it did. A live claim is never taken over; an expired one is.
	Claim(ctx context.Context, view ViewKey, holder string, lifetime time.Duration) (bool, error)
	// FindLive returns the view's claim, or nil when it has none or it has
	// expired.
	FindLive(ctx context.Context, view ViewKey) (*RenderClaim, error)
	// Release ends holder's claim on the view and leaves any other holder's
	// claim in place.
	Release(ctx context.Context, view ViewKey, holder string) error
}
