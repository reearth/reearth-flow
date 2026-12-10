package app

import (
	"context"
	"crypto/rand"
	"crypto/rsa"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/permission"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/trigger"
	"github.com/reearth/reearthx/servicetoken"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type accountsCall struct {
	field         string
	authorization string
	actAs         string
}

type fakeAccounts struct {
	calls             []accountsCall
	mu                sync.Mutex
	wsID              accountsid.WorkspaceID
	owner             accountsid.UserID
	refuseActingUsers bool
}

func newFakeAccounts(t *testing.T) (*fakeAccounts, string) {
	t.Helper()
	f := &fakeAccounts{wsID: accountsid.NewWorkspaceID(), owner: accountsid.NewUserID()}
	srv := httptest.NewServer(http.HandlerFunc(f.serve))
	t.Cleanup(srv.Close)
	return f, srv.URL
}

func (f *fakeAccounts) serve(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Query string `json:"query"`
	}
	_ = json.NewDecoder(r.Body).Decode(&body)

	members := fmt.Sprintf(`[{"__typename":"WorkspaceUserMember","userId":%q,"role":"owner","user":{"id":%q,"name":"m","email":"m@example.com"}}]`, f.owner.String(), f.owner.String())
	workspace := fmt.Sprintf(`{"id":%q,"name":"acme","alias":"acme","members":%s,"personal":false}`, f.wsID.String(), members)
	var field, data string
	switch {
	case strings.Contains(body.Query, "findByIDs("):
		field, data = "findByIDs", `{"findByIDs":[`+workspace+`]}`
	case strings.Contains(body.Query, "findByID("):
		field, data = "findByID", `{"findByID":`+workspace+`}`
	case strings.Contains(body.Query, "findByAlias("):
		field, data = "findByAlias", `{"findByAlias":`+workspace+`}`
	case strings.Contains(body.Query, "findByUser("):
		field, data = "findByUser", `{"findByUser":[`+workspace+`]}`
	case strings.Contains(body.Query, "checkPermission("):
		field, data = "checkPermission", `{"checkPermission":{"allowed":true}}`
	case strings.Contains(body.Query, "me{") || strings.Contains(body.Query, "me {"):
		field, data = "me", fmt.Sprintf(`{"me":{"id":%q,"name":"m","alias":"m","email":"m@example.com","myWorkspaceId":%q,"auths":[]}}`, f.owner.String(), f.wsID.String())
	default:
		field, data = body.Query, `null`
	}

	f.mu.Lock()
	f.calls = append(f.calls, accountsCall{field: field, authorization: r.Header.Get("Authorization"), actAs: r.Header.Get(servicetoken.ActAsHeader)})
	refuse := f.refuseActingUsers && r.Header.Get(servicetoken.ActAsHeader) != ""
	f.mu.Unlock()

	if refuse {
		http.Error(w, `{"error":"unauthorized"}`, http.StatusUnauthorized)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write([]byte(`{"data":` + data + `}`))
}

func (f *fakeAccounts) received() []accountsCall {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]accountsCall(nil), f.calls...)
}

type fakeTokenEndpoint struct {
	release  chan struct{}
	mu       sync.Mutex
	requests int
}

const clientToken = "client-token"

func newFakeTokenEndpoint(t *testing.T) (*fakeTokenEndpoint, string) {
	t.Helper()
	f := &fakeTokenEndpoint{release: make(chan struct{})}
	close(f.release)
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		f.mu.Lock()
		f.requests++
		release := f.release
		f.mu.Unlock()
		<-release
		w.Header().Set("Content-Type", "application/json")
		_, _ = fmt.Fprintf(w, `{"access_token":%q,"token_type":"Bearer","expires_in":3600}`, clientToken)
	}))
	t.Cleanup(srv.Close)
	return f, srv.URL
}

func (f *fakeTokenEndpoint) count() int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.requests
}

func newTestActingClient(t *testing.T, host string) (*gqlclient.Client, *fakeTokenEndpoint) {
	t.Helper()
	idp, tokenURL := newFakeTokenEndpoint(t)
	key, err := rsa.GenerateKey(rand.Reader, 2048)
	require.NoError(t, err)
	client, err := newActingAccountsClient(host, servicetoken.Config{
		TokenURL: tokenURL,
		ClientID: "flow-api",
		Audience: "https://accounts.example/",
		Key:      key,
	})
	require.NoError(t, err)
	return client, idp
}

func actingFor(t *testing.T, creator accountsid.UserID) context.Context {
	t.Helper()
	tr := trigger.New().NewID().Workspace(accountsid.NewWorkspaceID()).Deployment(id.NewDeploymentID()).
		Description("d").EventSource(trigger.EventSourceTypeAPIDriven).CreatedBy(&creator).MustBuild()
	a, err := tr.Authorize(tr.GenerateAuthToken())
	require.NoError(t, err)
	return adapter.AttachActingUser(adapter.AttachPermissionVerdictMemo(context.Background()), a)
}

func signedIn(ctx context.Context) context.Context {
	return adapter.AttachJWT(ctx, "user-token")
}

func TestAccountsClient_PermissionCheck(t *testing.T) {
	t.Run("signed in, asks accounts with the user's token for the user's own workspaces", func(t *testing.T) {
		accounts, host := newFakeAccounts(t)
		acting, idp := newTestActingClient(t, host)
		checker := permission.NewChecker(newAccountsClient(host), acting, rbac.ServiceName)

		allowed, err := checker.CheckPermission(signedIn(context.Background()), rbac.ResourceTrigger, rbac.ActionCreate, accounts.wsID)

		require.NoError(t, err)
		assert.True(t, allowed)
		assert.Equal(t, []accountsCall{
			{field: "me", authorization: "Bearer user-token"},
			{field: "findByUser", authorization: "Bearer user-token"},
			{field: "checkPermission", authorization: "Bearer user-token"},
		}, accounts.received(), "a session request never carries the client token or an act-as subject")
		assert.Zero(t, idp.count())
	})

	t.Run("without a token, denies and sends accounts nothing", func(t *testing.T) {
		accounts, host := newFakeAccounts(t)
		checker := permission.NewChecker(newAccountsClient(host), nil, rbac.ServiceName)

		allowed, err := checker.CheckPermission(context.Background(), rbac.ResourceTrigger, rbac.ActionCreate, accounts.wsID)

		assert.Error(t, err)
		assert.False(t, allowed)
		assert.Empty(t, accounts.received())
	})

	t.Run("acting with no acting client: no principal, and accounts is never asked", func(t *testing.T) {
		accounts, host := newFakeAccounts(t)
		checker := permission.NewChecker(newAccountsClient(host), nil, rbac.ServiceName)

		allowed, err := checker.CheckPermission(actingFor(t, accounts.owner), rbac.ResourceJob, rbac.ActionAny, accounts.wsID)

		assert.ErrorIs(t, err, gateway.ErrNoPrincipal)
		assert.False(t, allowed)
		assert.Empty(t, accounts.received())
	})

	t.Run("acting, asks accounts with the client token for the creator", func(t *testing.T) {
		accounts, host := newFakeAccounts(t)
		acting, idp := newTestActingClient(t, host)
		checker := permission.NewChecker(newAccountsClient(host), acting, rbac.ServiceName)

		allowed, err := checker.CheckPermission(actingFor(t, accounts.owner), rbac.ResourceJob, rbac.ActionAny, accounts.wsID)

		require.NoError(t, err)
		assert.True(t, allowed)
		actAs := "user:" + accounts.owner.String()
		assert.Equal(t, []accountsCall{
			{field: "findByUser", authorization: "Bearer " + clientToken, actAs: actAs},
			{field: "checkPermission", authorization: "Bearer " + clientToken, actAs: actAs},
		}, accounts.received())
		assert.Equal(t, 1, idp.count())
	})

	t.Run("concurrent acting checks share one client token fetch", func(t *testing.T) {
		accounts, host := newFakeAccounts(t)
		acting, idp := newTestActingClient(t, host)
		checker := permission.NewChecker(newAccountsClient(host), acting, rbac.ServiceName)
		release := make(chan struct{})
		idp.mu.Lock()
		idp.release = release
		idp.mu.Unlock()

		var wg sync.WaitGroup
		for range 8 {
			wg.Go(func() {
				allowed, err := checker.CheckPermission(actingFor(t, accounts.owner), rbac.ResourceJob, rbac.ActionAny, accounts.wsID)
				assert.NoError(t, err)
				assert.True(t, allowed)
			})
		}
		require.Eventually(t, func() bool { return idp.count() == 1 }, 5*time.Second, 10*time.Millisecond)
		time.Sleep(100 * time.Millisecond)
		close(release)
		wg.Wait()

		assert.Equal(t, 1, idp.count())
	})
}

func TestActingAccountsClient_RefusesARequestWithNoSubject(t *testing.T) {
	accounts, host := newFakeAccounts(t)
	acting, idp := newTestActingClient(t, host)

	_, err := acting.WorkspaceRepo.FindByUser(context.Background(), accounts.owner.String())

	assert.ErrorIs(t, err, errNoActAsSubject)
	assert.Empty(t, accounts.received(), "no anonymous client token reaches accounts")
	assert.Zero(t, idp.count())
}

func TestAccountsClient_WorkspaceReads(t *testing.T) {
	reads := map[string]func(ctx context.Context, f *fakeAccounts, host string) (any, error){
		"findByID": func(ctx context.Context, f *fakeAccounts, host string) (any, error) {
			return newAccountsClient(host).WorkspaceRepo.FindByID(ctx, f.wsID.String())
		},
		"findByIDs": func(ctx context.Context, f *fakeAccounts, host string) (any, error) {
			return newAccountsClient(host).WorkspaceRepo.FindByIDs(ctx, []string{f.wsID.String()})
		},
		"findByAlias": func(ctx context.Context, f *fakeAccounts, host string) (any, error) {
			return newAccountsClient(host).WorkspaceRepo.FindByAlias(ctx, "acme")
		},
	}

	for field, read := range reads {
		t.Run(field+" signed in", func(t *testing.T) {
			accounts, host := newFakeAccounts(t)

			got, err := read(signedIn(context.Background()), accounts, host)

			require.NoError(t, err)
			assert.NotNil(t, got)
			assert.Equal(t, []accountsCall{{field: field, authorization: "Bearer user-token"}}, accounts.received())
		})

		t.Run(field+" without a token", func(t *testing.T) {
			accounts, host := newFakeAccounts(t)

			_, err := read(context.Background(), accounts, host)

			assert.Error(t, err)
			assert.Empty(t, accounts.received())
		})
	}
}
