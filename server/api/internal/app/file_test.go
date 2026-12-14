package app

import (
	"context"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/labstack/echo/v4"
	"github.com/labstack/echo/v4/middleware"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/fs"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/spf13/afero"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// artifactFakeFile records the name the route handed to ReadArtifact. The
// gateway is embedded so the methods this test never calls do not have to be
// written out; calling one would nil-panic and fail loudly.
type artifactFakeFile struct {
	gateway.File
	lastName string
}

func (f *artifactFakeFile) ReadArtifact(_ context.Context, name string) (io.ReadCloser, int64, error) {
	f.lastName = name
	return io.NopCloser(strings.NewReader("{}")), 2, nil
}

// A feature view's entry point is nested, so the artifacts route has to match
// more than one path segment and hand the whole remainder to the repo. This
// pins that: the URLs GetFeatureViewURL builds are the feature's only public
// entry point, and nothing else would notice if the route stopped serving them.
func TestServeFilesArtifactsMatchesNestedPaths(t *testing.T) {
	for _, tc := range []struct {
		name string
		path string
		want string
	}{
		{"single segment stays matched", "/artifacts/a.glb", "a.glb"},
		{"cesium entry point", "/artifacts/job1/feature-view/n1.out/tiles-all-abc/tileset.json", "job1/feature-view/n1.out/tiles-all-abc/tileset.json"},
		{"vector tile", "/artifacts/job1/feature-view/n1.out/tiles-f-abc/7/1/2.mvt", "job1/feature-view/n1.out/tiles-f-abc/7/1/2.mvt"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			repo := &artifactFakeFile{}
			e := echo.New()
			serveFiles(e, repo)

			rec := httptest.NewRecorder()
			e.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, tc.path, nil))

			assert.Equal(t, http.StatusOK, rec.Code)
			assert.Equal(t, tc.want, repo.lastName)
		})
	}
}

// The content type is derived from the name the handler reports, which for a
// nested path is the whole remainder rather than a bare file name.
func TestServeFilesArtifactsContentTypeFromNestedName(t *testing.T) {
	repo := &artifactFakeFile{}
	e := echo.New()
	serveFiles(e, repo)

	rec := httptest.NewRecorder()
	e.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/artifacts/j/feature-view/f/k/model.glb", nil))

	assert.Equal(t, http.StatusOK, rec.Code)
	assert.Contains(t, rec.Header().Get("Content-Type"), "model/gltf-binary")
}

// closeRecorder is a ReadArtifact body that records whether it was closed.
type closeRecorder struct {
	io.Reader
	closed bool
}

func (c *closeRecorder) Close() error {
	c.closed = true
	return nil
}

type closingFakeFile struct {
	gateway.File
	body *closeRecorder
}

func (f *closingFakeFile) ReadArtifact(context.Context, string) (io.ReadCloser, int64, error) {
	f.body = &closeRecorder{Reader: strings.NewReader("{}")}
	return f.body, 2, nil
}

// Every tile of a view is served through this route, and each read opens a
// storage object. A HEAD never reads the body, so the handler has to close it
// rather than leave that to the stream.
func TestServeFilesClosesWhatItReads(t *testing.T) {
	for _, method := range []string{http.MethodGet, http.MethodHead} {
		t.Run(method, func(t *testing.T) {
			repo := &closingFakeFile{}
			e := echo.New()
			serveFiles(e, repo)

			rec := httptest.NewRecorder()
			e.ServeHTTP(rec, httptest.NewRequest(method, "/artifacts/j/feature-view/f/k/0/0/0.mvt", nil))

			assert.Equal(t, http.StatusOK, rec.Code)
			require.NotNil(t, repo.body)
			assert.True(t, repo.body.closed)
		})
	}
}

// The engine stats a file with HEAD and reads it with GET, and its storage
// client fails either one without a Content-Length.
func TestServeFilesContentLength(t *testing.T) {
	mfs := afero.NewMemMapFs()
	require.NoError(t, afero.WriteFile(mfs, "metadata/metadata-1.json", []byte(`{"jobId":"1"}`), 0666))
	repo, err := fs.NewFile(mfs, "", "")
	require.NoError(t, err)

	e := echo.New()
	e.Use(middleware.Gzip())
	serveFiles(e, repo)

	for _, method := range []string{http.MethodHead, http.MethodGet} {
		t.Run(method, func(t *testing.T) {
			rec := httptest.NewRecorder()
			e.ServeHTTP(rec, httptest.NewRequest(method, "/metadata/metadata-1.json", nil))

			assert.Equal(t, http.StatusOK, rec.Code)
			assert.Equal(t, "13", rec.Header().Get(echo.HeaderContentLength))
			assert.Equal(t, "application/json", rec.Header().Get(echo.HeaderContentType))
		})
	}

	// The gzip middleware drops Content-Length from any response to a client
	// that accepts gzip, HEAD included. The engine sends no Accept-Encoding.
	for _, tc := range []struct {
		method   string
		encoding string
	}{
		{http.MethodHead, ""},
		{http.MethodGet, "gzip"},
	} {
		t.Run(tc.method+" accepting gzip", func(t *testing.T) {
			req := httptest.NewRequest(tc.method, "/metadata/metadata-1.json", nil)
			req.Header.Set(echo.HeaderAcceptEncoding, "gzip")
			rec := httptest.NewRecorder()
			e.ServeHTTP(rec, req)

			assert.Equal(t, http.StatusOK, rec.Code)
			assert.Empty(t, rec.Header().Get(echo.HeaderContentLength))
			assert.Equal(t, tc.encoding, rec.Header().Get(echo.HeaderContentEncoding))
		})
	}
}
