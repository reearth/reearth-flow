package app

import (
	"errors"
	"net/http"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	authserver "github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"github.com/reearth/reearthx/servicetoken"
	"go.opentelemetry.io/contrib/instrumentation/net/http/otelhttp"
)

const accountsTimeoutSec = 30

var errNoActAsSubject = errors.New("accounts: a client token request must act for a subject")

func newAccountsClient(host string) *gqlclient.Client {
	return authserver.RequireUserToken(gqlclient.NewClient(host, accountsTimeoutSec, otelhttp.NewTransport(authserver.NewDynamicAuthTransport())))
}

func newActingAccountsClient(host string, caller servicetoken.Config) (*gqlclient.Client, error) {
	source, err := servicetoken.New(caller)
	if err != nil {
		return nil, err
	}
	clientToken, err := servicetoken.NewTransport(source, host, http.DefaultTransport)
	if err != nil {
		return nil, err
	}
	transport := otelhttp.NewTransport(gqlclient.NewAccountsTransport(requireSubject{clientToken}, gqlclient.InternalServiceFlowAPI))
	return gqlclient.NewClient(host, accountsTimeoutSec, transport), nil
}

type requireSubject struct {
	next http.RoundTripper
}

func (r requireSubject) RoundTrip(req *http.Request) (*http.Response, error) {
	if _, ok := servicetoken.SubjectFrom(req.Context()); !ok {
		if req.Body != nil {
			_ = req.Body.Close()
		}
		return nil, errNoActAsSubject
	}
	return r.next.RoundTrip(req)
}
