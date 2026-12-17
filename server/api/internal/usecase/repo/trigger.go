package repo

import (
	"context"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
)

type Trigger interface {
	Filtered(WorkspaceFilter) Trigger
	FindByID(context.Context, id.TriggerID) (*trigger.Trigger, error)
	FindByIDs(context.Context, id.TriggerIDList) ([]*trigger.Trigger, error)
	FindByWorkspace(context.Context, accountsid.WorkspaceID, *interfaces.PaginationParam, *string) ([]*trigger.Trigger, *interfaces.PageBasedInfo, error)
	FindByDeployment(context.Context, id.DeploymentID) ([]*trigger.Trigger, error)
	Remove(context.Context, id.TriggerID) error
	Save(context.Context, *trigger.Trigger) error
	// UpdateLastTriggered sets only the trigger's last triggered time, so concurrent runs do not overwrite each other's or a user's changes.
	UpdateLastTriggered(context.Context, id.TriggerID, time.Time) error
}
