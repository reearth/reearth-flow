package memory

import (
	"testing"

	"github.com/reearth/reearth-flow/api/internal/testutil/repotest"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
)

func TestViewRenderClaim(t *testing.T) {
	repotest.ViewRenderClaim(t, func(*testing.T) repo.ViewRenderClaim { return NewViewRenderClaim() })
}
