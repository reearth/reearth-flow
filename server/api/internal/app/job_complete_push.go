package app

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
)

// pushEnvelope is the body a Pub/Sub push subscription sends; data is base64 in JSON, so []byte decodes it.
type pushEnvelope struct {
	Message struct {
		MessageID string `json:"messageId"`
		Data      []byte `json:"data"`
	} `json:"message"`
}

type jobCompletePushHandler struct {
	auth      *schedulerAuth
	reconcile func(context.Context, id.JobID) (*job.Job, error)
}

// HandleJobCompletePush finalizes the job a flow-job-complete message names; non-2xx makes Pub/Sub redeliver.
func (h *jobCompletePushHandler) HandleJobCompletePush(c echo.Context) error {
	ctx := c.Request().Context()
	if err := h.auth.authenticate(ctx, c.Request().Header.Get(echo.HeaderAuthorization)); err != nil {
		log.Warnfc(ctx, "[JobCompletePush] refused a push: %v", err)
		return c.NoContent(http.StatusUnauthorized)
	}

	// A message that can never be processed is acked, or Pub/Sub would redeliver it until it expires.
	var envelope pushEnvelope
	if err := json.NewDecoder(c.Request().Body).Decode(&envelope); err != nil {
		log.Errorfc(ctx, "[JobCompletePush] dropped a push with an unreadable body: %v", err)
		return c.NoContent(http.StatusNoContent)
	}
	var event struct {
		JobID string `json:"jobId"`
	}
	if err := json.Unmarshal(envelope.Message.Data, &event); err != nil {
		log.Errorfc(ctx, "[JobCompletePush] dropped message %s with unreadable data: %v", envelope.Message.MessageID, err)
		return c.NoContent(http.StatusNoContent)
	}
	jobID, err := id.JobIDFrom(event.JobID)
	if err != nil {
		log.Errorfc(ctx, "[JobCompletePush] dropped message %s with invalid job ID %q", envelope.Message.MessageID, event.JobID)
		return c.NoContent(http.StatusNoContent)
	}

	j, err := h.reconcile(ctx, jobID)
	if errors.Is(err, rerror.ErrNotFound) {
		log.Warnfc(ctx, "[JobCompletePush] dropped message %s for unknown job %s", envelope.Message.MessageID, jobID)
		return c.NoContent(http.StatusNoContent)
	}
	if err != nil {
		log.Errorfc(ctx, "[JobCompletePush] failed to reconcile job %s: %v", jobID, err)
		return c.NoContent(http.StatusInternalServerError)
	}
	// The subscriber may not have stored the event yet, or Batch not caught up: redeliver later.
	if !j.Status().IsTerminal() {
		log.Infofc(ctx, "[JobCompletePush] job %s is still %s; asking for redelivery", jobID, j.Status())
		return c.NoContent(http.StatusServiceUnavailable)
	}
	return c.NoContent(http.StatusNoContent)
}

// SetupJobCompletePushRoute registers the endpoint a Pub/Sub push subscription on flow-job-complete calls.
func SetupJobCompletePushRoute(e *echo.Echo, auth *schedulerAuth) {
	h := &jobCompletePushHandler{
		auth: auth,
		reconcile: func(ctx context.Context, jobID id.JobID) (*job.Job, error) {
			return adapter.Usecases(ctx).Job.Reconcile(ctx, jobID)
		},
	}
	e.POST("/api/jobs/complete-events", h.HandleJobCompletePush)
}
