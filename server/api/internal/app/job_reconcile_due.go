package app

import (
	"context"
	"net/http"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearthx/log"
)

type jobReconcileDueHandler struct {
	auth         *serviceAccountAuth
	reconcileDue func(context.Context) (interfaces.ReconcileDueResult, error)
}

// HandleReconcileDue reconciles the jobs nothing else may finish; Cloud Scheduler calls it on a fixed interval.
func (h *jobReconcileDueHandler) HandleReconcileDue(c echo.Context) error {
	ctx := c.Request().Context()
	if err := h.auth.authenticate(ctx, c.Request().Header.Get(echo.HeaderAuthorization)); err != nil {
		log.Warnfc(ctx, "[JobReconcileDue] refused a call: %v", err)
		return c.NoContent(http.StatusUnauthorized)
	}

	res, err := h.reconcileDue(ctx)
	if err != nil {
		log.Errorfc(ctx, "[JobReconcileDue] stopped after %d jobs: %v", res.Checked, err)
		return c.NoContent(http.StatusInternalServerError)
	}
	log.Infofc(ctx, "[JobReconcileDue] checked %d jobs: %d still unfinished, %d errors, %d left for the next call", res.Checked, res.Unfinished, res.Errors, res.Deferred)
	return c.JSON(http.StatusOK, res)
}

// SetupJobReconcileDueRoute registers the endpoint a Cloud Scheduler job calls to reconcile unwatched jobs.
func SetupJobReconcileDueRoute(e *echo.Echo, auth *serviceAccountAuth) {
	h := &jobReconcileDueHandler{
		auth: auth,
		reconcileDue: func(ctx context.Context) (interfaces.ReconcileDueResult, error) {
			return adapter.Usecases(ctx).Job.ReconcileDue(ctx)
		},
	}
	e.POST("/api/jobs/reconcile", h.HandleReconcileDue)
}
