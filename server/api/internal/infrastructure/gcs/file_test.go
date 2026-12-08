package gcs

import (
	"bytes"
	"context"
	"io"
	"net/url"
	"os"
	"testing"
	"time"

	"cloud.google.com/go/storage"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"google.golang.org/api/option"
)

func TestGetGCSObjectURL(t *testing.T) {
	e, _ := url.Parse("https://hoge.com/assets/xxx.yyy")
	b, _ := url.Parse("https://hoge.com/assets")
	assert.Equal(t, e, getGCSObjectURL(b, "xxx.yyy"))
}

func TestGetGCSObjectNameFromURL(t *testing.T) {
	u, _ := url.Parse("https://hoge.com/assets/xxx.yyy")
	b, _ := url.Parse("https://hoge.com")
	b2, _ := url.Parse("https://hoge2.com")
	assert.Equal(t, "assets/xxx.yyy", getGCSObjectNameFromURL(b, u, gcsAssetBasePath))
	assert.Equal(t, "", getGCSObjectNameFromURL(b2, u, gcsAssetBasePath))
	assert.Equal(t, "", getGCSObjectNameFromURL(nil, u, gcsAssetBasePath))
	assert.Equal(t, "", getGCSObjectNameFromURL(b, nil, gcsAssetBasePath))
}

func TestGetGCSObjectNameFromURL_WithUnderscores(t *testing.T) {
	tests := []struct {
		name        string
		baseURL     string
		objectURL   string
		gcsBasePath string
		expected    string
	}{
		{
			name:        "simple underscore",
			baseURL:     "https://hoge.com",
			objectURL:   "https://hoge.com/assets/my_file.txt",
			gcsBasePath: "assets",
			expected:    "assets/my_file.txt",
		},
		{
			name:        "multiple underscores",
			baseURL:     "https://hoge.com",
			objectURL:   "https://hoge.com/assets/my_long_file_name.txt",
			gcsBasePath: "assets",
			expected:    "assets/my_long_file_name.txt",
		},
		{
			name:        "different base URL",
			baseURL:     "https://hoge2.com",
			objectURL:   "https://hoge.com/assets/my_file.txt",
			gcsBasePath: "assets",
			expected:    "", // should fail due to different host
		},
		{
			name:        "underscore in path",
			baseURL:     "https://hoge.com",
			objectURL:   "https://hoge.com/assets/folder_name/my_file.txt",
			gcsBasePath: "assets",
			expected:    "assets/folder_name/my_file.txt",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			base, _ := url.Parse(tt.baseURL)
			objectURL, _ := url.Parse(tt.objectURL)
			result := getGCSObjectNameFromURL(base, objectURL, tt.gcsBasePath)
			assert.Equal(t, tt.expected, result)
		})
	}
}

func TestGetGCSObjectURL_WithUnderscores(t *testing.T) {
	tests := []struct {
		name       string
		baseURL    string
		objectName string
		expected   string
	}{
		{
			name:       "simple underscore",
			baseURL:    "https://hoge.com/assets",
			objectName: "my_file.txt",
			expected:   "https://hoge.com/assets/my_file.txt",
		},
		{
			name:       "multiple underscores",
			baseURL:    "https://hoge.com/assets",
			objectName: "my_long_file_name.txt",
			expected:   "https://hoge.com/assets/my_long_file_name.txt",
		},
		{
			name:       "underscore with path",
			baseURL:    "https://hoge.com/assets",
			objectName: "folder/my_file.txt",
			expected:   "https://hoge.com/assets/folder/my_file.txt",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			base, _ := url.Parse(tt.baseURL)
			expected, _ := url.Parse(tt.expected)
			result := getGCSObjectURL(base, tt.objectName)
			assert.Equal(t, expected, result)
		})
	}
}

func TestIssueUploadAssetLink_SignedURLFailureHidesCauseFromClient(t *testing.T) {
	client, err := storage.NewClient(context.Background(), option.WithoutAuthentication())
	assert.NoError(t, err)

	baseURL, _ := url.Parse("https://storage.googleapis.com/mybucket")
	repo := &fileRepo{
		bucketName: "mybucket",
		base:       baseURL,
		client:     client,
	}

	var buf bytes.Buffer
	log.SetOutput(&buf)
	defer log.SetOutput(os.Stderr)

	link, err := repo.IssueUploadAssetLink(context.Background(), gateway.IssueUploadAssetParam{
		UUID:      "test-uuid",
		Filename:  "test.txt",
		ExpiresAt: time.Now().Add(time.Hour),
		Workspace: "ws",
	})

	assert.Nil(t, link)
	assert.ErrorIs(t, err, gateway.ErrSignedURLFailed)
	assert.Equal(t, gateway.ErrSignedURLFailed.Error(), err.Error(), "client-visible error must not carry the upstream provider detail")
	assert.Contains(t, buf.String(), "SignedURL failed", "underlying cause must still be logged server-side")
}

func TestProbeSignedURL_LogsOnFailure(t *testing.T) {
	client, err := storage.NewClient(context.Background(), option.WithoutAuthentication())
	assert.NoError(t, err)

	baseURL, _ := url.Parse("https://storage.googleapis.com/mybucket")
	repo := &fileRepo{
		bucketName: "mybucket",
		base:       baseURL,
		client:     client,
	}

	var buf bytes.Buffer
	log.SetOutput(&buf)
	defer log.SetOutput(os.Stderr)

	repo.probeSignedURL(context.Background())

	assert.Contains(t, buf.String(), "startup SignedURL probe failed")
}

func TestGetJobLogURL(t *testing.T) {
	baseURL, _ := url.Parse("https://storage.googleapis.com/mybucket")
	repo := &fileRepo{
		bucketName: "mybucket",
		base:       baseURL,
	}

	logURL := repo.GetJobLogURL("job123")
	expected := "https://storage.googleapis.com/mybucket/artifacts/job123/action-log/all.log"
	assert.Equal(t, expected, logURL)
}

func TestGetJobWorkerLogURL(t *testing.T) {
	baseURL, _ := url.Parse("https://storage.googleapis.com/mybucket")
	repo := &fileRepo{
		bucketName: "mybucket",
		base:       baseURL,
	}

	workerLogURL := repo.GetJobWorkerLogURL("job123")
	expected := "https://storage.googleapis.com/mybucket/artifacts/job123/worker/worker.log"
	assert.Equal(t, expected, workerLogURL)
}

func TestGetJobUserFacingLogURL(t *testing.T) {
	baseURL, _ := url.Parse("https://storage.googleapis.com/mybucket")
	repo := &fileRepo{
		bucketName: "mybucket",
		base:       baseURL,
	}

	userFacingLogURL := repo.GetJobUserFacingLogURL("job123")
	expected := "https://storage.googleapis.com/mybucket/artifacts/job123/user-facing-log/user-facing.log"
	assert.Equal(t, expected, userFacingLogURL)
}

func TestSanitizePath(t *testing.T) {
	for name, want := range map[string]string{
		// Names that stay under the base they are joined onto are kept, cleaned.
		"a.glb":                             "a.glb",
		"job/feature-view/f/k/tileset.json": "job/feature-view/f/k/tileset.json",
		"a/../b.yml":                        "b.yml",
		"..hidden":                          "..hidden",
		"/abs.yml":                          "/abs.yml",
		// Names that would leave it are refused.
		"..":                          "",
		"../workflows/x.yml":          "",
		"a/../../workflows/x.yml":     "",
		"job/../../../metadata/m.zip": "",
		".":                           "",
		"":                            "",
	} {
		assert.Equal(t, want, sanitizePath(name), "sanitizePath(%q)", name)
	}
}

// The read routes pass a client-supplied name straight to these. A name that
// climbs out of the route's prefix must be refused before storage is touched:
// the repo here has no client, so reaching the bucket would panic.
func TestReadsRefuseANameThatLeavesTheirPrefix(t *testing.T) {
	f := &fileRepo{bucketName: "flow-bucket"}
	ctx := context.Background()

	for name, read := range map[string]func(context.Context, string) (io.ReadCloser, int64, error){
		"artifact": f.ReadArtifact,
		"asset":    f.ReadAsset,
		"workflow": f.ReadWorkflow,
		"metadata": f.ReadMetadata,
	} {
		for _, p := range []string{"../workflows/x.yml", "a/../../workflows/x.yml", ".."} {
			_, _, err := read(ctx, p)
			assert.ErrorIs(t, err, rerror.ErrNotFound, "%s read of %q", name, p)
		}
	}
}
