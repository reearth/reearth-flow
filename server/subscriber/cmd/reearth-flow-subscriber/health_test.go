package main

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/stretchr/testify/assert"
)

func TestHealthChecker_Handler_NoAuth(t *testing.T) {
	t.Parallel()

	// Create a minimal config without auth
	conf := &Config{
		RedisURL: "redis://localhost:6379",
	}

	// Create health checker with nil clients (will skip their checks)
	hc := NewHealthChecker(conf, "test-version", nil, nil, nil, nil)
	assert.NotNil(t, hc)

	// Create request
	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()

	// Execute handler
	handler := hc.Handler()
	handler(rec, req)

	// Should return OK (200) since no actual checks are performed with nil clients
	assert.Equal(t, http.StatusOK, rec.Code)
}

func TestHealthChecker_Handler_WithAuth_Unauthorized(t *testing.T) {
	t.Parallel()

	// Create a config with auth
	conf := &Config{
		RedisURL:            "redis://localhost:6379",
		HealthCheckUsername: "admin",
		HealthCheckPassword: "secret",
	}

	hc := NewHealthChecker(conf, "test-version", nil, nil, nil, nil)
	assert.NotNil(t, hc)

	// Create request without auth
	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()

	// Execute handler
	handler := hc.Handler()
	handler(rec, req)

	// Should return unauthorized
	assert.Equal(t, http.StatusUnauthorized, rec.Code)
}

func TestHealthChecker_Handler_WithAuth_Authorized(t *testing.T) {
	t.Parallel()

	// Create a config with auth
	conf := &Config{
		RedisURL:            "redis://localhost:6379",
		HealthCheckUsername: "admin",
		HealthCheckPassword: "secret",
	}

	hc := NewHealthChecker(conf, "test-version", nil, nil, nil, nil)
	assert.NotNil(t, hc)

	// Create request with correct auth
	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	req.SetBasicAuth("admin", "secret")
	rec := httptest.NewRecorder()

	// Execute handler
	handler := hc.Handler()
	handler(rec, req)

	// Should succeed (200)
	assert.Equal(t, http.StatusOK, rec.Code)
}

func TestHealthChecker_Handler_WithAuth_WrongPassword(t *testing.T) {
	t.Parallel()

	// Create a config with auth
	conf := &Config{
		RedisURL:            "redis://localhost:6379",
		HealthCheckUsername: "admin",
		HealthCheckPassword: "secret",
	}

	hc := NewHealthChecker(conf, "test-version", nil, nil, nil, nil)
	assert.NotNil(t, hc)

	// Create request with wrong password
	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	req.SetBasicAuth("admin", "wrong-password")
	rec := httptest.NewRecorder()

	// Execute handler
	handler := hc.Handler()
	handler(rec, req)

	// Should return unauthorized
	assert.Equal(t, http.StatusUnauthorized, rec.Code)
}

func TestHealthCheckError_Error(t *testing.T) {
	t.Parallel()

	err := &HealthCheckError{
		Failures: map[string]string{
			"redis": "connection refused",
		},
	}

	assert.Equal(t, "health check failed", err.Error())
}

func TestHealthChecker_Handler_PostgresDown(t *testing.T) {
	t.Parallel()

	conf := &Config{LiveBackend: LiveBackendPostgres}
	hc := NewHealthChecker(conf, "test-version", nil, nil, func(context.Context) error {
		return errors.New("connection refused")
	}, nil)

	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()
	hc.Handler()(rec, req)

	assert.Equal(t, http.StatusServiceUnavailable, rec.Code)
	assert.Contains(t, rec.Body.String(), "postgres")
}

func TestHealthChecker_Handler_NodeDiagnosticsDownIsReportedNotFatal(t *testing.T) {
	t.Parallel()

	conf := &Config{LiveBackend: LiveBackendRedis, DiagnosticSubscriptionID: "diag-sub"}
	hc := NewHealthChecker(conf, "test-version", nil, nil, nil, func(context.Context) error {
		return errors.New("node_diagnostics not ready: node_diagnostics: no SELECT privilege")
	})

	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()
	hc.Handler()(rec, req)

	assert.Equal(t, http.StatusOK, rec.Code, "a diagnostics outage must not fail the probe")
	assert.Contains(t, rec.Body.String(), "Partially Available")
	assert.Contains(t, rec.Body.String(), "node-diagnostics")
	assert.Contains(t, rec.Body.String(), errNodeDiagnosticsUnavailable.Error())
	assert.NotContains(t, rec.Body.String(), "privilege", "the detailed error stays in the logs")
}

func TestHealthChecker_Handler_LiveStoreAndNodeDiagnosticsUp(t *testing.T) {
	t.Parallel()

	conf := &Config{LiveBackend: LiveBackendPostgres, DiagnosticSubscriptionID: "diag-sub"}
	ok := func(context.Context) error { return nil }
	hc := NewHealthChecker(conf, "test-version", nil, nil, ok, ok)

	req := httptest.NewRequest(http.MethodGet, "/health", nil)
	rec := httptest.NewRecorder()
	hc.Handler()(rec, req)

	assert.Equal(t, http.StatusOK, rec.Code)
}
