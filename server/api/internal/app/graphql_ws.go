package app

import (
	"context"
	"net/http"
	"regexp"
	"strings"

	"github.com/99designs/gqlgen/graphql/handler/transport"
	"github.com/reearth/reearth-flow/api/internal/adapter"
)

func wsInitFunc(ctx context.Context, initPayload transport.InitPayload) (context.Context, *transport.InitPayload, error) {
	auth := initPayload.Authorization()
	if auth == "" {
		if headers, ok := initPayload["headers"].(map[string]any); ok {
			for _, key := range []string{"authorization", "Authorization"} {
				if v, ok := headers[key].(string); ok && v != "" {
					auth = v
					break
				}
			}
		}
	}
	if token := strings.TrimPrefix(auth, "Bearer "); token != "" {
		ctx = adapter.AttachJWT(ctx, token)
	}
	return ctx, &initPayload, nil
}

// wsOriginChecker accepts a WebSocket upgrade whose Origin is empty or matches an entry of
// origins: exactly, by "*" alone, or by a pattern where "*" matches any run of characters and "?" one.
func wsOriginChecker(origins []string) func(*http.Request) bool {
	anyOrigin := false
	exact := make(map[string]struct{}, len(origins))
	var patterns []*regexp.Regexp
	for _, o := range origins {
		switch {
		case o == "*":
			anyOrigin = true
		case strings.ContainsAny(o, "*?"):
			p := regexp.QuoteMeta(o)
			p = strings.ReplaceAll(p, `\*`, ".*")
			p = strings.ReplaceAll(p, `\?`, ".")
			if re, err := regexp.Compile("^" + p + "$"); err == nil {
				patterns = append(patterns, re)
			}
		default:
			exact[o] = struct{}{}
		}
	}

	return func(r *http.Request) bool {
		origin := r.Header.Get("Origin")
		if origin == "" || anyOrigin {
			return true
		}
		if _, ok := exact[origin]; ok {
			return true
		}
		// The CORS middleware applies the same bound before trying its patterns.
		if len(origin) > 253+3+5 || !strings.Contains(origin, "://") {
			return false
		}
		for _, re := range patterns {
			if re.MatchString(origin) {
				return true
			}
		}
		return false
	}
}
