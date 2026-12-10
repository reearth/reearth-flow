package app

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/fs"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/memory"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/permission"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interactor"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/rerror"
	"github.com/spf13/afero"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type cancelServer struct {
	e        *echo.Echo
	accounts *fakeAccounts
	jobs     *memory.Job
	triggers *memory.Trigger
}

type acceptingBatch struct {
	gateway.Batch
}

func (acceptingBatch) CancelJob(context.Context, string) error { return nil }

func newCancelServer(t *testing.T, withActingClient bool) *cancelServer {
	t.Helper()
	accounts, host := newFakeAccounts(t)
	var acting *gqlclient.Client
	if withActingClient {
		acting, _ = newTestActingClient(t, host)
	}
	checker := permission.NewChecker(newAccountsClient(host), acting, rbac.ServiceName)
	files, err := fs.NewFile(afero.NewMemMapFs(), "", "")
	require.NoError(t, err)
	jobs, triggers := memory.NewJob(), memory.NewTrigger()
	uc := interfaces.Container{
		Job: interactor.NewJob(&repo.Container{Job: jobs, Trigger: triggers}, &gateway.Container{Batch: acceptingBatch{}, File: files}, checker),
	}
	e := echo.New()
	e.Use(UsecaseMiddleware(&uc))
	SetupJobRoutes(e)
	return &cancelServer{e: e, accounts: accounts, jobs: jobs, triggers: triggers}
}

func (s *cancelServer) apiTrigger(t *testing.T, creator *accountsid.UserID) (*trigger.Trigger, string, *job.Job) {
	t.Helper()
	ctx := context.Background()
	wid, did := s.accounts.wsID, id.NewDeploymentID()
	tr := trigger.New().NewID().Workspace(wid).Deployment(did).
		Description("api").EventSource(trigger.EventSourceTypeAPIDriven).CreatedBy(creator).MustBuild()
	token := tr.GenerateAuthToken()
	require.NoError(t, s.triggers.Save(ctx, tr))
	j := job.New().NewID().Workspace(wid).Deployment(&did).Status(job.StatusRunning).MustBuild()
	require.NoError(t, s.jobs.Save(ctx, j))
	return tr, token, j
}

func (s *cancelServer) cancel(jobID id.JobID, triggerID id.TriggerID, token string) *httptest.ResponseRecorder {
	body := fmt.Sprintf(`{"triggerId":%q}`, triggerID.String())
	req := httptest.NewRequest(http.MethodPost, "/api/jobs/"+jobID.String()+"/cancel", strings.NewReader(body))
	req.Header.Set(echo.HeaderContentType, echo.MIMEApplicationJSON)
	req.Header.Set(echo.HeaderAuthorization, "Bearer "+token)
	rec := httptest.NewRecorder()
	s.e.ServeHTTP(rec, req)
	return rec
}

func TestCancelJob(t *testing.T) {
	t.Run("a wrong token: 401 and accounts is never asked", func(t *testing.T) {
		s := newCancelServer(t, false)
		creator := accountsid.NewUserID()
		tr, _, j := s.apiTrigger(t, &creator)

		rec := s.cancel(j.ID(), tr.ID(), trigger.AuthTokenPrefix+"wrong")

		assert.Equal(t, http.StatusUnauthorized, rec.Code)
		assert.JSONEq(t, `{"error":"invalid authentication token"}`, rec.Body.String())
		assert.Empty(t, s.accounts.received())
	})

	t.Run("an unknown trigger answers exactly as a wrong token", func(t *testing.T) {
		s := newCancelServer(t, false)
		creator := accountsid.NewUserID()
		_, token, j := s.apiTrigger(t, &creator)

		rec := s.cancel(j.ID(), id.NewTriggerID(), token)

		assert.Equal(t, http.StatusUnauthorized, rec.Code)
		assert.JSONEq(t, `{"error":"invalid authentication token"}`, rec.Body.String())
		assert.Empty(t, s.accounts.received())
	})

	t.Run("a trigger with no creator: 403 and accounts is never asked", func(t *testing.T) {
		s := newCancelServer(t, false)
		tr, token, j := s.apiTrigger(t, nil)

		rec := s.cancel(j.ID(), tr.ID(), token)

		assert.Equal(t, http.StatusForbidden, rec.Code)
		assert.Empty(t, s.accounts.received())
	})

	t.Run("a valid token with a creator: 403, since no accounts client can act for the creator", func(t *testing.T) {
		s := newCancelServer(t, false)
		creator := accountsid.NewUserID()
		tr, token, j := s.apiTrigger(t, &creator)

		rec := s.cancel(j.ID(), tr.ID(), token)

		assert.Equal(t, http.StatusForbidden, rec.Code)
		assert.Empty(t, s.accounts.received())
		stored, err := s.jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		assert.Equal(t, job.StatusRunning, stored.Status())
	})

	t.Run("with an acting client, a valid token cancels as the creator", func(t *testing.T) {
		s := newCancelServer(t, true)
		creator := s.accounts.owner
		tr, token, j := s.apiTrigger(t, &creator)

		rec := s.cancel(j.ID(), tr.ID(), token)

		require.Equal(t, http.StatusOK, rec.Code, rec.Body.String())
		stored, err := s.jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		assert.Equal(t, job.StatusCancelled, stored.Status())
		actAs := "user:" + creator.String()
		assert.Equal(t, []accountsCall{
			{field: "findByUser", authorization: "Bearer " + clientToken, actAs: actAs},
			{field: "checkPermission", authorization: "Bearer " + clientToken, actAs: actAs},
		}, s.accounts.received())
	})

	t.Run("with an acting client, a creator outside the job's workspace is refused", func(t *testing.T) {
		s := newCancelServer(t, true)
		outsider := accountsid.NewUserID()
		tr, token, j := s.apiTrigger(t, &outsider)

		rec := s.cancel(j.ID(), tr.ID(), token)

		assert.Equal(t, http.StatusForbidden, rec.Code)
		stored, err := s.jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		assert.Equal(t, job.StatusRunning, stored.Status())
		for _, call := range s.accounts.received() {
			assert.NotEqual(t, "checkPermission", call.field, "a creator not in the workspace is denied before any permission check")
		}
	})

	t.Run("with an acting client, a creator accounts refuses to act for: 403", func(t *testing.T) {
		t.Parallel()

		s := newCancelServer(t, true)
		s.accounts.refuseActingUsers = true
		creator := s.accounts.owner
		tr, token, j := s.apiTrigger(t, &creator)

		rec := s.cancel(j.ID(), tr.ID(), token)

		assert.Equal(t, http.StatusForbidden, rec.Code, rec.Body.String())
		stored, err := s.jobs.FindByID(context.Background(), j.ID())
		require.NoError(t, err)
		assert.Equal(t, job.StatusRunning, stored.Status())
	})

	t.Run("a job of another deployment: 401", func(t *testing.T) {
		s := newCancelServer(t, false)
		creator := accountsid.NewUserID()
		tr, token, _ := s.apiTrigger(t, &creator)
		_, _, other := s.apiTrigger(t, &creator)

		rec := s.cancel(other.ID(), tr.ID(), token)

		assert.Equal(t, http.StatusUnauthorized, rec.Code)
		assert.Empty(t, s.accounts.received())
	})

	t.Run("an unknown job: 401, as for a job of another deployment", func(t *testing.T) {
		s := newCancelServer(t, false)
		creator := accountsid.NewUserID()
		tr, token, _ := s.apiTrigger(t, &creator)

		rec := s.cancel(id.NewJobID(), tr.ID(), token)

		assert.Equal(t, http.StatusUnauthorized, rec.Code)
		assert.Empty(t, s.accounts.received())
	})
}

func TestCancelError(t *testing.T) {
	t.Parallel()

	for name, tc := range map[string]struct {
		err  error
		want int
	}{
		"a wrong token: 401":                     {interfaces.ErrInvalidTriggerToken, http.StatusUnauthorized},
		"a job of another deployment: 401":       {interfaces.ErrJobNotInTriggerDeployment, http.StatusUnauthorized},
		"a trigger with no creator: 403":         {trigger.ErrNoCreator, http.StatusForbidden},
		"nobody to decide for: 403":              {gateway.ErrNoPrincipal, http.StatusForbidden},
		"a creator who may not cancel: 403":      {interfaces.ErrOperationDenied, http.StatusForbidden},
		"an unknown job: 404":                    {rerror.ErrNotFound, http.StatusNotFound},
		"a job that has already finished: 409":   {fmt.Errorf("%w: current status is COMPLETED", interfaces.ErrJobNotCancellable), http.StatusConflict},
		"any other error: 500 without its cause": {errors.New("batch unavailable"), http.StatusInternalServerError},
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			rec := httptest.NewRecorder()
			c := echo.New().NewContext(httptest.NewRequest(http.MethodPost, "/api/jobs/x/cancel", nil), rec)

			require.NoError(t, cancelError(c, tc.err))

			assert.Equal(t, tc.want, rec.Code)
			assert.NotContains(t, rec.Body.String(), "batch unavailable")
		})
	}
}
