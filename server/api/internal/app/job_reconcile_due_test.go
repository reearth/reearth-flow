package app

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// reconcileDueCall sends one call to a handler whose sweep answers with res and err, and reports the response and whether the sweep ran.
func reconcileDueCall(t *testing.T, claims map[string]any, authorization string, res interfaces.ReconcileDueResult, err error) (*httptest.ResponseRecorder, bool) {
	t.Helper()
	ran := false
	h := &jobReconcileDueHandler{
		auth: testServiceAccountAuth(claims, nil),
		reconcileDue: func(context.Context) (interfaces.ReconcileDueResult, error) {
			ran = true
			return res, err
		},
	}
	req := httptest.NewRequest(http.MethodPost, "/api/jobs/reconcile", nil)
	if authorization != "" {
		req.Header.Set(echo.HeaderAuthorization, authorization)
	}
	rec := httptest.NewRecorder()
	require.NoError(t, h.HandleReconcileDue(echo.New().NewContext(req, rec)))
	return rec, ran
}

func TestJobReconcileDue(t *testing.T) {
	t.Parallel()

	schedulerSA := serviceAccountClaims(testServiceAccount, true)

	t.Run("a scheduler call reconciles and reports the counts", func(t *testing.T) {
		t.Parallel()

		rec, ran := reconcileDueCall(t, schedulerSA, "Bearer good", interfaces.ReconcileDueResult{Checked: 3, Unfinished: 1, Errors: 1}, nil)

		assert.True(t, ran)
		assert.Equal(t, http.StatusOK, rec.Code)
		assert.JSONEq(t, `{"checked":3,"unfinished":1,"errors":1,"deferred":0}`, rec.Body.String())
	})

	t.Run("a call with no token is refused", func(t *testing.T) {
		t.Parallel()

		rec, ran := reconcileDueCall(t, schedulerSA, "", interfaces.ReconcileDueResult{}, nil)

		assert.False(t, ran)
		assert.Equal(t, http.StatusUnauthorized, rec.Code)
	})

	t.Run("a token for another service account is refused", func(t *testing.T) {
		t.Parallel()

		rec, ran := reconcileDueCall(t, serviceAccountClaims("someone@project.iam.gserviceaccount.com", true), "Bearer good", interfaces.ReconcileDueResult{}, nil)

		assert.False(t, ran)
		assert.Equal(t, http.StatusUnauthorized, rec.Code)
	})

	t.Run("a sweep that cannot list its jobs fails", func(t *testing.T) {
		t.Parallel()

		rec, ran := reconcileDueCall(t, schedulerSA, "Bearer good", interfaces.ReconcileDueResult{}, errors.New("connection reset"))

		assert.True(t, ran)
		assert.Equal(t, http.StatusInternalServerError, rec.Code)
	})
}
