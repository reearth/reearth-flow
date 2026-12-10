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
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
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

// pushRecorder records the events it was asked to reconcile and answers with reconcile.
type pushRecorder struct {
	reconcile func(id.JobID) (*job.Job, error)
	called    []id.JobID
	events    []*gateway.JobCompleteEvent
}

func (r *pushRecorder) handler(claims map[string]any) *jobCompletePushHandler {
	return &jobCompletePushHandler{
		auth: testServiceAccountAuth(claims, nil),
		reconcile: func(_ context.Context, event *gateway.JobCompleteEvent) (*job.Job, error) {
			jobID := id.MustJobID(event.JobID)
			r.called = append(r.called, jobID)
			r.events = append(r.events, event)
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

	pushSA := serviceAccountClaims(testServiceAccount, true)

	t.Run("a finished job is acked", func(t *testing.T) {
		t.Parallel()
		jobID := id.NewJobID()
		r := &pushRecorder{reconcile: func(jobID id.JobID) (*job.Job, error) {
			return jobWithStatus(jobID, job.StatusCompleted), nil
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+jobID.String()+`","result":"success","timestamp":"2026-12-01T10:00:00Z"}`))

		assert.Equal(t, http.StatusNoContent, code)
		assert.Equal(t, []id.JobID{jobID}, r.called)
		require.Len(t, r.events, 1)
		assert.Equal(t, "success", r.events[0].Result, "the pushed event reaches reconcile")
		assert.Equal(t, time.Date(2026, 12, 1, 10, 0, 0, 0, time.UTC), r.events[0].Timestamp)
	})

	t.Run("a finished job whose outputs are not listed yet asks for redelivery", func(t *testing.T) {
		t.Parallel()
		jobID := id.NewJobID()
		r := &pushRecorder{reconcile: func(jobID id.JobID) (*job.Job, error) {
			j := jobWithStatus(jobID, job.StatusCompleted)
			j.SetArtifactsPending(true)
			return j, nil
		}}

		code := push(t, r.handler(pushSA), "Bearer good", pushBody(`{"jobId":"`+jobID.String()+`","result":"success"}`))

		assert.Equal(t, http.StatusServiceUnavailable, code)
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
		assert.Equal(t, http.StatusUnauthorized, push(t, r.handler(serviceAccountClaims("someone@else.iam.gserviceaccount.com", true)), "Bearer good", body))
		assert.Empty(t, r.called)
	})

	t.Run("no push service account configured refuses every push", func(t *testing.T) {
		t.Parallel()
		h := &jobCompletePushHandler{
			auth: newServiceAccountAuth("", testAudience, nil),
			reconcile: func(context.Context, *gateway.JobCompleteEvent) (*job.Job, error) {
				t.Fatal("reconcile must not run")
				return nil, nil
			},
		}

		assert.Equal(t, http.StatusUnauthorized, push(t, h, "Bearer good", pushBody(`{"jobId":"`+id.NewJobID().String()+`"}`)))
	})
}
