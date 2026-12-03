package app

import (
	"context"
	"encoding/base64"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/labstack/echo/v4"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// pushBody wraps data the way a Pub/Sub push subscription does.
func pushBody(data string) string {
	return `{"message":{"messageId":"1","data":"` + base64.StdEncoding.EncodeToString([]byte(data)) + `"},"subscription":"projects/p/subscriptions/s"}`
}

func jobWithStatus(jobID id.JobID, status job.Status) *job.Job {
	return job.New().ID(jobID).Workspace(accountsid.NewWorkspaceID()).Status(status).StartedAt(time.Now()).MustBuild()
}

// pushRecorder records the job IDs it was asked to reconcile and answers with reconcile.
type pushRecorder struct {
	reconcile func(id.JobID) (*job.Job, error)
	called    []id.JobID
}

func (r *pushRecorder) handler(claims map[string]any) *jobCompletePushHandler {
	return &jobCompletePushHandler{
		auth: testSchedulerAuth(claims, nil),
		reconcile: func(_ context.Context, jobID id.JobID) (*job.Job, error) {
			r.called = append(r.called, jobID)
			return r.reconcile(jobID)
		},
	}
}

func push(t *testing.T, h *jobCompletePushHandler, authorization, body string) int {
	t.Helper()
	req := httptest.NewRequest(http.MethodPost, "/api/jobs/complete-events", strings.NewReader(body))
	if authorization != "" {
		req.Header.Set(echo.HeaderAuthorization, authorization)
	}
	rec := httptest.NewRecorder()
	require.NoError(t, h.HandleJobCompletePush(echo.New().NewContext(req, rec)))
	return rec.Code
}

func TestJobCompletePush(t *testing.T) {
	t.Parallel()

	pushSA := schedulerClaims(testSchedulerSA, true)

	t.Run("a finished job is acked", func(t *testing.T) {
		t.Parallel()
		jobID := id.NewJobID()
		r := &pushRecorder{reconcile: func(jobID id.JobID) (*job.Job, error) {
			return jobWithStatus(jobID, job.StatusCompleted), nil
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+jobID.String()+`","result":"success"}`))

		assert.Equal(t, http.StatusNoContent, code)
		assert.Equal(t, []id.JobID{jobID}, r.called)
	})

	t.Run("a job not finished yet asks for redelivery", func(t *testing.T) {
		t.Parallel()
		jobID := id.NewJobID()
		r := &pushRecorder{reconcile: func(jobID id.JobID) (*job.Job, error) {
			return jobWithStatus(jobID, job.StatusRunning), nil
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+jobID.String()+`"}`))

		assert.Equal(t, http.StatusServiceUnavailable, code)
	})

	t.Run("a reconcile error asks for redelivery", func(t *testing.T) {
		t.Parallel()
		r := &pushRecorder{reconcile: func(id.JobID) (*job.Job, error) {
			return nil, errors.New("db down")
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+id.NewJobID().String()+`"}`))

		assert.Equal(t, http.StatusInternalServerError, code)
	})

	t.Run("an unknown job is acked", func(t *testing.T) {
		t.Parallel()
		r := &pushRecorder{reconcile: func(id.JobID) (*job.Job, error) {
			return nil, rerror.ErrNotFound
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+id.NewJobID().String()+`"}`))

		assert.Equal(t, http.StatusNoContent, code)
	})

	t.Run("a message that can never be processed is acked without reconciling", func(t *testing.T) {
		t.Parallel()
		for _, body := range []string{"not json", pushBody("not json"), pushBody(`{"jobId":"not-a-uuid"}`)} {
			r := &pushRecorder{reconcile: func(id.JobID) (*job.Job, error) {
				t.Fatal("reconcile must not run")
				return nil, nil
			}}

			assert.Equal(t, http.StatusNoContent, push(t, r.handler(pushSA), "Bearer good", body), body)
			assert.Empty(t, r.called)
		}
	})

	t.Run("a push without a valid token is refused without reconciling", func(t *testing.T) {
		t.Parallel()
		body := pushBody(`{"jobId":"` + id.NewJobID().String() + `"}`)
		r := &pushRecorder{reconcile: func(id.JobID) (*job.Job, error) {
			t.Fatal("reconcile must not run")
			return nil, nil
		}}

		assert.Equal(t, http.StatusUnauthorized, push(t, r.handler(pushSA), "", body))
		assert.Equal(t, http.StatusUnauthorized, push(t, r.handler(pushSA), "Bearer bad", body))
		assert.Equal(t, http.StatusUnauthorized, push(t, r.handler(schedulerClaims("someone@else.iam.gserviceaccount.com", true)), "Bearer good", body))
		assert.Empty(t, r.called)
	})

	t.Run("no push service account configured refuses every push", func(t *testing.T) {
		t.Parallel()
		h := &jobCompletePushHandler{
			auth: newSchedulerAuth("", testSchedulerAudience),
			reconcile: func(context.Context, id.JobID) (*job.Job, error) {
				t.Fatal("reconcile must not run")
				return nil, nil
			},
		}

		assert.Equal(t, http.StatusUnauthorized, push(t, h, "Bearer good", pushBody(`{"jobId":"`+id.NewJobID().String()+`"}`)))
	})
}
