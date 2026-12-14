package postgres

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/gen"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearthx/pgxx"
	"github.com/reearth/reearthx/rerror"
)

// ViewRenderClaim takes every time from the database's clock, so API instances
// whose clocks differ still agree on when a claim expires.
type ViewRenderClaim struct {
	c *pgxx.Client
}

var _ repo.ViewRenderClaim = (*ViewRenderClaim)(nil)

func NewViewRenderClaim(c *pgxx.Client) *ViewRenderClaim {
	return &ViewRenderClaim{c: c}
}

func (r *ViewRenderClaim) q(ctx context.Context) *gen.Queries {
	return gen.New(r.c.DB(ctx))
}

func (r *ViewRenderClaim) Claim(ctx context.Context, view repo.ViewKey, holder string, lifetime time.Duration) (bool, error) {
	_, err := r.q(ctx).ClaimViewRender(ctx, gen.ClaimViewRenderParams{
		JobID:           view.JobID.String(),
		FileID:          view.FileID,
		ViewKey:         view.Key,
		Holder:          holder,
		LifetimeSeconds: lifetime.Seconds(),
	})
	if errors.Is(err, pgx.ErrNoRows) {
		return false, nil
	}
	if err != nil {
		return false, rerror.ErrInternalByWithContext(ctx, pgxx.WrapError(err))
	}
	return true, nil
}

func (r *ViewRenderClaim) FindLive(ctx context.Context, view repo.ViewKey) (*repo.RenderClaim, error) {
	row, err := r.q(ctx).FindLiveViewRender(ctx, gen.FindLiveViewRenderParams{
		JobID:   view.JobID.String(),
		FileID:  view.FileID,
		ViewKey: view.Key,
	})
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, rerror.ErrInternalByWithContext(ctx, pgxx.WrapError(err))
	}
	return &repo.RenderClaim{StartedAt: row.StartedAt, ExpiresAt: row.ExpiresAt}, nil
}

func (r *ViewRenderClaim) Release(ctx context.Context, view repo.ViewKey, holder string) error {
	err := r.q(ctx).ReleaseViewRender(ctx, gen.ReleaseViewRenderParams{
		JobID:   view.JobID.String(),
		FileID:  view.FileID,
		ViewKey: view.Key,
		Holder:  holder,
	})
	if err != nil {
		return rerror.ErrInternalByWithContext(ctx, pgxx.WrapError(err))
	}
	return nil
}
