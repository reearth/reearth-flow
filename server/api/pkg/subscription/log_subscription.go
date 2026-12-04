package subscription

import (
	"github.com/reearth/reearth-flow/api/pkg/log"
)

type LogManager = Broker[*log.Log]

func NewLogManager() *LogManager {
	return NewBroker[*log.Log](DefaultMaxQueue)
}
