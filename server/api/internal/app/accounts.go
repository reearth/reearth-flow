package app

import (
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	authserver "github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"go.opentelemetry.io/contrib/instrumentation/net/http/otelhttp"
)

const accountsTimeoutSec = 30

func newAccountsClient(host string) *gqlclient.Client {
	return authserver.RequireUserToken(gqlclient.NewClient(host, accountsTimeoutSec, otelhttp.NewTransport(authserver.NewDynamicAuthTransport())))
}
