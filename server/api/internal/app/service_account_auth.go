package app

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"google.golang.org/api/idtoken"
)

var errServiceAccountUnauthorized = errors.New("not signed by the expected service account")

// serviceAccountAuth guards a public route that only one Google service account may call, such as Cloud Scheduler or a Pub/Sub push.
// The OIDC token Google signs for that account is the only proof a request came from it.
type serviceAccountAuth struct {
	validate       func(ctx context.Context, token, audience string) (*idtoken.Payload, error)
	serviceAccount string
	audience       string
}

// newServiceAccountAuth checks tokens with validate, or with idtoken.Validate when it is nil.
func newServiceAccountAuth(serviceAccount, audience string, validate func(ctx context.Context, token, audience string) (*idtoken.Payload, error)) *serviceAccountAuth {
	if validate == nil {
		validate = idtoken.Validate
	}
	return &serviceAccountAuth{
		validate:       validate,
		serviceAccount: serviceAccount,
		audience:       audience,
	}
}

// authenticate accepts only a Google-signed, unexpired ID token for audience whose email is serviceAccount.
// With no service account configured it refuses everything.
func (a *serviceAccountAuth) authenticate(ctx context.Context, authorization string) error {
	if a == nil || a.serviceAccount == "" || a.audience == "" {
		return fmt.Errorf("%w: no service account configured", errServiceAccountUnauthorized)
	}
	token, ok := strings.CutPrefix(authorization, "Bearer ")
	if !ok || token == "" {
		return fmt.Errorf("%w: no bearer token", errServiceAccountUnauthorized)
	}
	payload, err := a.validate(ctx, token, a.audience)
	if err != nil {
		return fmt.Errorf("%w: %v", errServiceAccountUnauthorized, err)
	}
	email, _ := payload.Claims["email"].(string)
	verified, _ := payload.Claims["email_verified"].(bool)
	if !verified || email != a.serviceAccount {
		return fmt.Errorf("%w: token is for %q, not %q", errServiceAccountUnauthorized, email, a.serviceAccount)
	}
	return nil
}
