package auth

import (
	"net/http"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
)

type DynamicAuthTransport struct {
	transport *gqlclient.AccountsTransport
}

func NewDynamicAuthTransport() *DynamicAuthTransport {
	return &DynamicAuthTransport{
		transport: gqlclient.NewAccountsTransport(http.DefaultTransport, gqlclient.InternalServiceFlowAPI),
	}
}

func (t DynamicAuthTransport) RoundTrip(req *http.Request) (*http.Response, error) {
	if token := userToken(req.Context()); token != "" {
		req.Header.Set("Authorization", "Bearer "+token)
	}

	return t.transport.RoundTrip(req)
}
