package postgres_test

import (
	"testing"

	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/postgres/pgtest"
	"github.com/reearth/reearth-flow/api/internal/testutil/repotest"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearthx/pgxx"
)

func TestViewRenderClaim(t *testing.T) {
	connect := pgtest.Connect(t)
	repotest.ViewRenderClaim(t, func(t *testing.T) repo.ViewRenderClaim {
		return postgres.NewViewRenderClaim(pgxx.NewClient(connect(t)))
	})
}
