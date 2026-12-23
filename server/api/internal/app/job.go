package app

import (
	"errors"
	"net/http"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
)

type JobHandler struct{}

func NewJobHandler() *JobHandler {
	return &JobHandler{}
}

// CancelJob godoc
// @Summary      Cancel a running job
// @Description  Cancel a job that an API trigger started. Requires the trigger's auth token. The user who created the trigger must be allowed to cancel the job, even if someone else has regenerated the token since.
// @Tags         jobs
// @Accept       json
// @Produce      json
// @Param        jobId    path      string             true  "The runId returned from trigger execution"
// @Param        request  body      job.CancelRequest  true  "Cancel request with triggerId and optional authToken"
// @Success      200      {object}  job.CancelResponse "Cancellation response with runID, deploymentID, and status"
// @Failure      400      {object}  object             "Invalid request"
// @Failure      401      {object}  object             "Missing or invalid authentication token, or no such job started by the trigger"
// @Failure      403      {object}  object             "The trigger has no recorded creator, its creator may not cancel the job, or the API cannot check the creator's permissions yet"
// @Failure      404      {object}  object             "The job was deleted during the cancel"
// @Failure      409      {object}  object             "Job has already finished"
// @Failure      500      {object}  object             "Internal server error"
// @Router       /api/jobs/{jobId}/cancel [post]
// @Security     BearerAuth
func (h *JobHandler) CancelJob(c echo.Context) error {
	jobID, err := id.JobIDFrom(c.Param("jobId"))
	if err != nil {
		return c.JSON(http.StatusBadRequest, map[string]string{"error": "invalid job ID"})
	}

	var req job.CancelRequest
	if err := c.Bind(&req); err != nil {
		return c.JSON(http.StatusBadRequest, map[string]string{"error": "invalid request body"})
	}

	if err := req.Validate(); err != nil {
		return c.JSON(http.StatusBadRequest, map[string]string{"error": err.Error()})
	}

	var token string
	authHeader := c.Request().Header.Get("Authorization")
	if len(authHeader) > 7 && authHeader[:7] == "Bearer " {
		token = authHeader[7:]
	} else if req.AuthToken != "" {
		token = req.AuthToken
	}

	if token == "" {
		return c.JSON(http.StatusUnauthorized, map[string]string{"error": "missing authentication token"})
	}

	triggerID, err := id.TriggerIDFrom(req.TriggerID)
	if err != nil {
		return c.JSON(http.StatusBadRequest, map[string]string{"error": "invalid trigger ID"})
	}

	ctx := c.Request().Context()
	cancelledJob, err := adapter.Usecases(ctx).Job.CancelWithTriggerToken(ctx, interfaces.CancelWithTriggerTokenParam{
		JobID:     jobID,
		TriggerID: triggerID,
		Token:     token,
	})
	if err != nil {
		return cancelError(c, err)
	}

	resp := job.CancelResponse{
		RunID:        cancelledJob.ID().String(),
		DeploymentID: cancelledJob.Deployment().String(),
		Status:       string(cancelledJob.Status()),
	}

	return c.JSON(http.StatusOK, resp)
}

func cancelError(c echo.Context, err error) error {
	switch {
	case errors.Is(err, interfaces.ErrInvalidTriggerToken):
		return c.JSON(http.StatusUnauthorized, map[string]string{"error": "invalid authentication token"})
	case errors.Is(err, interfaces.ErrJobNotStartedByTrigger):
		return c.JSON(http.StatusUnauthorized, map[string]string{"error": err.Error()})
	case errors.Is(err, trigger.ErrNoCreator),
		errors.Is(err, interfaces.ErrOperationDenied):
		return c.JSON(http.StatusForbidden, map[string]string{"error": "the trigger's token may not cancel this job"})
	case errors.Is(err, gateway.ErrNoPrincipal):
		return c.JSON(http.StatusForbidden, map[string]string{"error": "cancelling with a trigger's token is not available yet"})
	case errors.Is(err, rerror.ErrNotFound):
		return c.JSON(http.StatusNotFound, map[string]string{"error": "job not found"})
	case errors.Is(err, interfaces.ErrJobNotCancellable):
		return c.JSON(http.StatusConflict, map[string]string{"error": err.Error()})
	}
	log.Errorfc(c.Request().Context(), "[Job] cancel of job %s failed: %v", c.Param("jobId"), err)
	return c.JSON(http.StatusInternalServerError, map[string]string{"error": "internal server error"})
}

func SetupJobRoutes(e *echo.Echo) {
	h := NewJobHandler()
	e.POST("/api/jobs/:jobId/cancel", h.CancelJob)
}
