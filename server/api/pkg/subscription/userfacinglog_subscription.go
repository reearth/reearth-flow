package subscription

import (
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
)

type UserFacingLogManager = Broker[*userfacinglog.UserFacingLog]

func NewUserFacingLogManager() *UserFacingLogManager {
	return NewBroker[*userfacinglog.UserFacingLog](DefaultMaxQueue)
}
