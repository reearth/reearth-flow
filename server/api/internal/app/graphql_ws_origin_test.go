package app

import (
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/labstack/echo/v4/middleware"
	"github.com/stretchr/testify/assert"
)

func TestWsOriginChecker(t *testing.T) {
	t.Parallel()

	origins := []string{
		"https://flow.test.reearth.dev",
		"https://pr-*---reearth-flow-web-6yxenhqnsq-uc.a.run.app",
		"https://staging-?.example.com",
		"http://localhost:*",
	}

	tests := []struct {
		name   string
		origin string
		want   bool
	}{
		{name: "no origin header", origin: "", want: true},
		{name: "exact origin", origin: "https://flow.test.reearth.dev", want: true},
		{name: "preview origin matches pattern", origin: "https://pr-2906---reearth-flow-web-6yxenhqnsq-uc.a.run.app", want: true},
		{name: "localhost port matches pattern", origin: "http://localhost:3000", want: true},
		{name: "unlisted origin", origin: "https://evil.example.com", want: false},
		{name: "exact entry does not match a longer origin", origin: "https://flow.test.reearth.dev.evil.com", want: false},
		{name: "pattern is anchored at the start", origin: "https://xpr-1---reearth-flow-web-6yxenhqnsq-uc.a.run.app", want: false},
		{name: "pattern is anchored at the end", origin: "https://pr-1---reearth-flow-web-6yxenhqnsq-uc.a.run.app.evil.com", want: false},
		{name: "preview of another project", origin: "https://pr-1---reearth-flow-web-otherhash-uc.a.run.app", want: false},
		{name: "question mark matches one character", origin: "https://staging-1.example.com", want: true},
		{name: "question mark does not match two characters", origin: "https://staging-12.example.com", want: false},
		{name: "null origin", origin: "null", want: false},
		{name: "scheme must match", origin: "http://flow.test.reearth.dev", want: false},
	}

	check := wsOriginChecker(origins)
	cors := corsAllows(origins)
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			t.Parallel()
			r := httptest.NewRequest(http.MethodGet, "/api/graphql", nil)
			if tt.origin != "" {
				r.Header.Set("Origin", tt.origin)
			}
			assert.Equal(t, tt.want, check(r))
			if tt.origin != "" {
				assert.Equal(t, cors(tt.origin), check(r), "WebSocket and CORS disagree on %q", tt.origin)
			}
		})
	}
}

func TestWsOriginChecker_Star(t *testing.T) {
	t.Parallel()

	r := httptest.NewRequest(http.MethodGet, "/api/graphql", nil)
	r.Header.Set("Origin", "https://anything.example.com")
	assert.True(t, wsOriginChecker([]string{"*"})(r))
}

// The CORS middleware treats an empty list as "*", so this case is not cross-checked.
func TestWsOriginChecker_NoOrigins(t *testing.T) {
	t.Parallel()

	r := httptest.NewRequest(http.MethodGet, "/api/graphql", nil)
	r.Header.Set("Origin", "https://flow.test.reearth.dev")
	assert.False(t, wsOriginChecker(nil)(r))
}

// corsAllows reports whether the CORS middleware configured with origins
// accepts a preflight from origin.
func corsAllows(origins []string) func(origin string) bool {
	e := echo.New()
	h := middleware.CORSWithConfig(middleware.CORSConfig{AllowOrigins: origins})(func(c echo.Context) error {
		return c.NoContent(http.StatusOK)
	})
	return func(origin string) bool {
		req := httptest.NewRequest(http.MethodOptions, "/api/graphql", nil)
		req.Header.Set("Origin", origin)
		req.Header.Set("Access-Control-Request-Method", http.MethodPost)
		rec := httptest.NewRecorder()
		_ = h(e.NewContext(req, rec))
		return rec.Header().Get(echo.HeaderAccessControlAllowOrigin) != ""
	}
}
