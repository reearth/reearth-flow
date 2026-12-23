package otel

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestIsLoopback(t *testing.T) {
	tests := []struct {
		endpoint string
		want     bool
	}{
		{"localhost:4317", true},
		{"127.0.0.1:4317", true},
		{"[::1]:4317", true},
		{"localhost", true},
		{"collector.example.com:4317", false},
		{"10.0.0.5:4317", false},
	}

	for _, tt := range tests {
		t.Run(tt.endpoint, func(t *testing.T) {
			assert.Equal(t, tt.want, isLoopback(tt.endpoint))
		})
	}
}

// TestCreateResource_GCPOnCloudRun runs the GCP resource detector against a fake
// metadata server and Cloud Run environment. Off GCP the detector returns nothing,
// so without this a mismatch between go.opentelemetry.io/otel/sdk and
// go.opentelemetry.io/contrib/detectors/gcp (each stamps its own semconv schema URL)
// only shows up on Cloud Run, where initTracer exits on the
// "conflicting Schema URL" error and the container never listens.
func TestCreateResource_GCPOnCloudRun(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Metadata-Flavor", "Google")
		switch {
		case strings.HasSuffix(r.URL.Path, "/project/project-id"):
			_, _ = w.Write([]byte("test-project"))
		case strings.HasSuffix(r.URL.Path, "/instance/region"):
			_, _ = w.Write([]byte("projects/123/regions/asia-northeast1"))
		default:
			_, _ = w.Write([]byte("test"))
		}
	}))
	t.Cleanup(srv.Close)

	t.Setenv("GCE_METADATA_HOST", strings.TrimPrefix(srv.URL, "http://"))
	t.Setenv("K_CONFIGURATION", "reearth-flow-api")
	t.Setenv("K_SERVICE", "reearth-flow-api")
	t.Setenv("K_REVISION", "reearth-flow-api-00001")

	res, err := createResource(context.Background(), &Config{ExporterType: ExporterTypeGCP})
	require.NoError(t, err)

	attrs := map[string]string{}
	for _, kv := range res.Attributes() {
		attrs[string(kv.Key)] = kv.Value.String()
	}
	assert.Equal(t, "gcp", attrs["cloud.provider"], "the GCP detector did not run")
	assert.Equal(t, "test-project", attrs[gcpProjectIDAttribute])
}
