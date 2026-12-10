package app

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"google.golang.org/api/idtoken"
)

const (
	testServiceAccount = "reearth-flow-scheduler@project.iam.gserviceaccount.com"
	testAudience       = "https://api.flow.example.com"
)

// testServiceAccountAuth accepts the token "good" for claims, as idtoken.Validate
// would for a valid token, and records the audience it was asked to check.
func testServiceAccountAuth(claims map[string]any, gotAudience *string) *serviceAccountAuth {
	a := newServiceAccountAuth(testServiceAccount, testAudience, nil)
	a.validate = func(_ context.Context, token, audience string) (*idtoken.Payload, error) {
		if gotAudience != nil {
			*gotAudience = audience
		}
		if token != "good" {
			return nil, errors.New("idtoken: invalid token")
		}
		return &idtoken.Payload{Audience: audience, Claims: claims}, nil
	}
	return a
}

func serviceAccountClaims(email string, verified bool) map[string]any {
	return map[string]any{"email": email, "email_verified": verified}
}

func TestServiceAccountAuth(t *testing.T) {
	t.Parallel()
	ctx := context.Background()

	t.Run("a token for the scheduler service account is accepted", func(t *testing.T) {
		t.Parallel()
		var audience string
		a := testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), &audience)

		require.NoError(t, a.authenticate(ctx, "Bearer good"))
		assert.Equal(t, testAudience, audience, "the token's audience is checked against Host")
	})

	for name, tc := range map[string]struct {
		auth          *serviceAccountAuth
		authorization string
	}{
		"no Authorization header":      {testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), nil), ""},
		"not a bearer token":           {testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), nil), "Basic good"},
		"empty bearer token":           {testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), nil), "Bearer "},
		"a token that does not verify": {testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), nil), "Bearer forged"},
		"another service account":      {testServiceAccountAuth(serviceAccountClaims("someone-else@project.iam.gserviceaccount.com", true), nil), "Bearer good"},
		"an unverified email":          {testServiceAccountAuth(serviceAccountClaims(testServiceAccount, false), nil), "Bearer good"},
		"a token with no email":        {testServiceAccountAuth(map[string]any{}, nil), "Bearer good"},
		"no service account configured": {
			func() *serviceAccountAuth {
				a := testServiceAccountAuth(serviceAccountClaims("", true), nil)
				a.serviceAccount = ""
				return a
			}(),
			"Bearer good",
		},
		"no auth at all": {nil, "Bearer good"},
	} {
		t.Run(name+" is refused", func(t *testing.T) {
			t.Parallel()
			assert.ErrorIs(t, tc.auth.authenticate(ctx, tc.authorization), errServiceAccountUnauthorized)
		})
	}
}

func TestExecuteScheduledTrigger_RefusesCallersOtherThanTheScheduler(t *testing.T) {
	t.Parallel()
	e := echo.New()
	SetupTriggerRoutes(e, testServiceAccountAuth(serviceAccountClaims(testServiceAccount, true), nil))

	for name, authorization := range map[string]string{
		"no token":     "",
		"forged token": "Bearer forged",
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			req := httptest.NewRequest(http.MethodPost, "/api/triggers/01jxxxxxxxxxxxxxxxxxxxxxxx/execute-scheduled", nil)
			if authorization != "" {
				req.Header.Set(echo.HeaderAuthorization, authorization)
			}
			rec := httptest.NewRecorder()

			e.ServeHTTP(rec, req)

			assert.Equal(t, http.StatusUnauthorized, rec.Code)
		})
	}

	t.Run("the scheduler's token gets past authentication", func(t *testing.T) {
		t.Parallel()
		req := httptest.NewRequest(http.MethodPost, "/api/triggers/not-a-trigger-id/execute-scheduled", nil)
		req.Header.Set(echo.HeaderAuthorization, "Bearer good")
		rec := httptest.NewRecorder()

		e.ServeHTTP(rec, req)

		// The trigger ID is checked only after authentication.
		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})
}
