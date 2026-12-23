package app

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/permission"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

type accountsCall struct {
	field         string
	authorization string
}

// fakeAccounts stands in for the accounts GraphQL API and records the root
// field and Authorization header of every request it receives.
type fakeAccounts struct {
	calls []accountsCall
	mu    sync.Mutex
	wsID  accountsid.WorkspaceID
}

func newFakeAccounts(t *testing.T) (*fakeAccounts, string) {
	t.Helper()
	f := &fakeAccounts{wsID: accountsid.NewWorkspaceID()}
	srv := httptest.NewServer(http.HandlerFunc(f.serve))
	t.Cleanup(srv.Close)
	return f, srv.URL
}

func (f *fakeAccounts) serve(w http.ResponseWriter, r *http.Request) {
	var body struct {
		Query string `json:"query"`
	}
	_ = json.NewDecoder(r.Body).Decode(&body)

	workspace := fmt.Sprintf(`{"id":%q,"name":"acme","alias":"acme","members":[],"personal":false}`, f.wsID.String())
	var field, data string
	switch {
	case strings.Contains(body.Query, "findByIDs("):
		field, data = "findByIDs", `{"findByIDs":[`+workspace+`]}`
	case strings.Contains(body.Query, "findByID("):
		field, data = "findByID", `{"findByID":`+workspace+`}`
	case strings.Contains(body.Query, "findByAlias("):
		field, data = "findByAlias", `{"findByAlias":`+workspace+`}`
	case strings.Contains(body.Query, "checkPermission("):
		field, data = "checkPermission", `{"checkPermission":{"allowed":true}}`
	default:
		field, data = body.Query, `null`
	}

	f.mu.Lock()
	f.calls = append(f.calls, accountsCall{field: field, authorization: r.Header.Get("Authorization")})
	f.mu.Unlock()

	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write([]byte(`{"data":` + data + `}`))
}

func (f *fakeAccounts) received() []accountsCall {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]accountsCall(nil), f.calls...)
}

func signedIn(ctx context.Context) context.Context {
	return adapter.AttachJWT(ctx, "user-token")
}

func TestAccountsClient_PermissionCheck(t *testing.T) {
	t.Parallel()

	t.Run("signed in, asks accounts with the user's token", func(t *testing.T) {
		t.Parallel()

		accounts, host := newFakeAccounts(t)
		client := newAccountsClient(host)
		checker := permission.NewChecker(client.CerbosRepo, client.WorkspaceRepo, rbac.ServiceName)

		allowed, err := checker.CheckPermission(signedIn(context.Background()), rbac.ResourceTrigger, rbac.ActionCreate, accounts.wsID)

		require.NoError(t, err)
		assert.True(t, allowed)
		assert.Equal(t, []accountsCall{
			{field: "findByID", authorization: "Bearer user-token"},
			{field: "checkPermission", authorization: "Bearer user-token"},
		}, accounts.received())
	})

	t.Run("without a token, denies and sends accounts nothing", func(t *testing.T) {
		t.Parallel()

		accounts, host := newFakeAccounts(t)
		client := newAccountsClient(host)
		checker := permission.NewChecker(client.CerbosRepo, client.WorkspaceRepo, rbac.ServiceName)

		allowed, err := checker.CheckPermission(context.Background(), rbac.ResourceTrigger, rbac.ActionCreate, accounts.wsID)

		assert.Error(t, err)
		assert.False(t, allowed)
		assert.Empty(t, accounts.received())
	})

	t.Run("without a token, a workspace a signed-in check already resolved still sends accounts nothing", func(t *testing.T) {
		t.Parallel()

		accounts, host := newFakeAccounts(t)
		client := newAccountsClient(host)
		checker := permission.NewChecker(client.CerbosRepo, client.WorkspaceRepo, rbac.ServiceName)

		_, err := checker.CheckPermission(signedIn(context.Background()), rbac.ResourceTrigger, rbac.ActionCreate, accounts.wsID)
		require.NoError(t, err)
		before := len(accounts.received())

		allowed, err := checker.CheckPermission(context.Background(), rbac.ResourceJob, rbac.ActionAny, accounts.wsID)

		assert.Error(t, err)
		assert.False(t, allowed)
		assert.Len(t, accounts.received(), before)
	})
}

func TestAccountsClient_WorkspaceReads(t *testing.T) {
	t.Parallel()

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
			t.Parallel()

			accounts, host := newFakeAccounts(t)

			got, err := read(signedIn(context.Background()), accounts, host)

			require.NoError(t, err)
			assert.NotNil(t, got)
			assert.Equal(t, []accountsCall{{field: field, authorization: "Bearer user-token"}}, accounts.received())
		})

		t.Run(field+" without a token", func(t *testing.T) {
			t.Parallel()

			accounts, host := newFakeAccounts(t)

			_, err := read(context.Background(), accounts, host)

			assert.Error(t, err)
			assert.Empty(t, accounts.received())
		})
	}
}
