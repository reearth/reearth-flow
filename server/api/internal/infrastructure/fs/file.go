package fs

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/url"
	"os"
	"path"
	"path/filepath"
	"time"

	"github.com/kennygrant/sanitize"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/asset"
	"github.com/reearth/reearth-flow/api/pkg/file"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/workflow"
	"github.com/reearth/reearthx/rerror"
	"github.com/spf13/afero"
)

type fileRepo struct {
	fs              afero.Fs
	assetUrlBase    *url.URL
	workflowUrlBase *url.URL
}

func (f *fileRepo) CheckIntermediateDataExists(context.Context, string, string) (bool, error) {
	panic("unimplemented")
}

func (f *fileRepo) GetIntermediateDataURL(context.Context, string, string) string {
	panic("unimplemented")
}

// Feature views are rendered by the engine worker straight into object
// storage, which this repo is not. These return "not supported" rather than
// panicking so a local filesystem deployment refuses a view request instead of
// taking the process down with it.

func (f *fileRepo) ResolveIntermediateDataURI(context.Context, string, string) (string, bool, error) {
	return "", false, gateway.ErrUnsupportedOperation
}

func (f *fileRepo) GetFeatureViewUploadURI(string, string) string {
	return ""
}

func (f *fileRepo) GetFeatureViewReportUploadURI(string, string, string) string {
	return ""
}

func (f *fileRepo) GetFeatureViewURL(string, string, string) string {
	return ""
}

func (f *fileRepo) ReadFeatureViewReport(context.Context, string, string, string) (io.ReadCloser, error) {
	return nil, gateway.ErrUnsupportedOperation
}

func (f *fileRepo) DeleteFeatureViewReport(context.Context, string, string, string) error {
	return gateway.ErrUnsupportedOperation
}

func (f *fileRepo) CheckFeatureViewFileExists(context.Context, string, string, string) (bool, error) {
	return false, gateway.ErrUnsupportedOperation
}

func (f *fileRepo) CheckJobLogExists(ctx context.Context, jobID string) (bool, error) {
	logPath := filepath.Join(metadataDir, fmt.Sprintf("job-%s.log", jobID))
	exists, err := afero.Exists(f.fs, logPath)
	if err != nil {
		return false, rerror.ErrInternalByWithContext(ctx, err)
	}
	return exists, nil
}

func (f *fileRepo) GetJobLogURL(jobID string) string {
	return fmt.Sprintf("file://%s/job-%s.log", metadataDir, jobID)
}

func (f *fileRepo) GetJobWorkerLogURL(jobID string) string {
	return fmt.Sprintf("file://%s/job-%s-worker.log", metadataDir, jobID)
}

func (f *fileRepo) ListJobArtifacts(ctx context.Context, jobID string) ([]string, error) {
	artifactsPath := filepath.Join(metadataDir, fmt.Sprintf("job-%s-artifacts", jobID))
	files, err := afero.ReadDir(f.fs, artifactsPath)
	if err != nil {
		if os.IsNotExist(err) {
			return []string{}, nil
		}
		return nil, rerror.ErrInternalByWithContext(ctx, err)
	}

	var artifacts []string
	for _, file := range files {
		artifacts = append(artifacts, file.Name())
	}
	return artifacts, nil
}

func (f *fileRepo) ReadArtifact(ctx context.Context, path string) (io.ReadCloser, int64, error) {
	return f.read(ctx, path)
}

func (f *fileRepo) ReadMetadata(ctx context.Context, name string) (io.ReadCloser, int64, error) {
	return f.read(ctx, filepath.Join(metadataDir, sanitize.Path(name)))
}

func (f *fileRepo) RemoveMetadata(ctx context.Context, u *url.URL) error {
	if u == nil {
		return nil
	}
	p := sanitize.Path(u.Path)
	if p == "" || !f.validateURL(u, f.workflowUrlBase) {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, filepath.Join(metadataDir, filepath.Base(p)))
}

func (f *fileRepo) UploadMetadata(ctx context.Context, jobID string, assets []string) (*url.URL, error) {
	metadataFile, err := f.generateMetadata(jobID, assets)
	if err != nil {
		return nil, err
	}

	filename := filepath.Join(metadataDir, sanitize.Path(metadataFile.Path))
	_, err = f.upload(ctx, filename, metadataFile.Content)
	if err != nil {
		return nil, err
	}

	return getFileURL(f.workflowUrlBase, metadataFile.Path), nil
}

func (f *fileRepo) generateMetadata(jobID string, assets []string) (*file.File, error) {
	artifactBaseUrl := "file://artifacts"
	assetBaseUrl := "file://assets"
	created := time.Now()

	metadata := &workflow.Metadata{
		ArtifactBaseUrl: artifactBaseUrl,
		Assets: workflow.Asset{
			BaseUrl: assetBaseUrl,
			Files:   assets,
		},
		JobID: jobID,
		Timestamps: workflow.Timestamp{
			Created: created,
		},
	}

	metadataJSON, err := json.Marshal(metadata)
	if err != nil {
		return nil, err
	}

	return &file.File{
		Content:     io.NopCloser(bytes.NewReader(metadataJSON)),
		Path:        fmt.Sprintf("metadata-%s.json", jobID),
		Size:        int64(len(metadataJSON)),
		ContentType: "application/json",
	}, nil
}

func NewFile(fs afero.Fs, assetUrlBase string, workflowUrlBase string) (gateway.File, error) {
	var err error
	aurlb, err := url.Parse(assetUrlBase)
	if err != nil {
		return nil, errors.New("invalid base URL")
	}
	wurlb, err := url.Parse(workflowUrlBase)
	if err != nil {
		return nil, errors.New("invalid base URL")
	}

	return &fileRepo{
		fs:              fs,
		assetUrlBase:    aurlb,
		workflowUrlBase: wurlb,
	}, nil
}

func (f *fileRepo) ReadAsset(ctx context.Context, filename string) (io.ReadCloser, int64, error) {
	return f.read(ctx, filepath.Join(assetDir, sanitize.Path(filename)))
}

func (f *fileRepo) ReadActions(ctx context.Context, filename string) (io.ReadCloser, error) {
	r, _, err := f.read(ctx, filepath.Join(actionsDir, sanitize.Path(filename)))
	return r, err
}

func (f *fileRepo) UploadAsset(ctx context.Context, file *file.File) (*url.URL, int64, error) {
	filename := sanitize.Path(newAssetID() + filepath.Ext(file.Path))
	size, err := f.upload(ctx, filepath.Join(assetDir, filename), file.Content)
	if err != nil {
		return nil, 0, err
	}
	return getFileURL(f.assetUrlBase, filename), size, nil
}

func (f *fileRepo) DeleteAsset(ctx context.Context, u *url.URL) error {
	if u == nil {
		return nil
	}
	p := sanitize.Path(u.Path)
	if p == "" || !f.validateURL(u, f.assetUrlBase) {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, filepath.Join(assetDir, filepath.Base(p)))
}

func (f *fileRepo) ReadWorkflow(ctx context.Context, filename string) (io.ReadCloser, int64, error) {
	return f.read(ctx, filepath.Join(workflowsDir, sanitize.Path(filename)))
}

func (f *fileRepo) UploadWorkflow(ctx context.Context, file *file.File) (*url.URL, error) {
	filename := sanitize.Path(newWorkflowID() + filepath.Ext(file.Path))
	_, err := f.upload(ctx, filepath.Join(workflowsDir, filename), file.Content)
	if err != nil {
		return nil, err
	}
	return getFileURL(f.workflowUrlBase, filename), nil
}

func (f *fileRepo) RemoveWorkflow(ctx context.Context, u *url.URL) error {
	if u == nil {
		return nil
	}
	p := sanitize.Path(u.Path)
	if p == "" || !f.validateURL(u, f.workflowUrlBase) {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, filepath.Join(workflowsDir, filepath.Base(p)))
}

func (f *fileRepo) CheckJobWorkerLogExists(ctx context.Context, jobID string) (bool, error) {
	logPath := filepath.Join(metadataDir, fmt.Sprintf("job-%s-worker.log", jobID))
	exists, err := afero.Exists(f.fs, logPath)
	if err != nil {
		return false, rerror.ErrInternalByWithContext(ctx, err)
	}
	return exists, nil
}

func (f *fileRepo) GetJobUserFacingLogURL(jobID string) string {
	return fmt.Sprintf("file://%s/job-%s-user-facing.log", metadataDir, jobID)
}

func (f *fileRepo) CheckJobUserFacingLogExists(ctx context.Context, jobID string) (bool, error) {
	logPath := filepath.Join(metadataDir, fmt.Sprintf("job-%s-user-facing.log", jobID))
	exists, err := afero.Exists(f.fs, logPath)
	if err != nil {
		return false, rerror.ErrInternalByWithContext(ctx, err)
	}
	return exists, nil
}

func (f *fileRepo) GetJobPreviewSchemaURL(jobID string) string {
	return fmt.Sprintf("file://%s/job-%s-schema-report.json", metadataDir, jobID)
}

func (f *fileRepo) GetJobPreviewSchemaUploadURI(jobID string) string {
	// Local dev: the worker writes and the server reads the same file:// path.
	return f.GetJobPreviewSchemaURL(jobID)
}

func (f *fileRepo) CheckJobPreviewSchemaExists(ctx context.Context, jobID string) (bool, error) {
	schemaPath := filepath.Join(metadataDir, fmt.Sprintf("job-%s-schema-report.json", jobID))
	exists, err := afero.Exists(f.fs, schemaPath)
	if err != nil {
		return false, rerror.ErrInternalByWithContext(ctx, err)
	}
	return exists, nil
}

func (f *fileRepo) UploadedAsset(_ context.Context, _ *asset.Upload) (*file.File, error) {
	return nil, gateway.ErrUnsupportedOperation
}

func (f *fileRepo) GetPublicAssetURL(uuid string, filename string) (*url.URL, error) {
	return nil, gateway.ErrUnsupportedOperation
}

// helpers

func (f *fileRepo) read(ctx context.Context, filename string) (io.ReadCloser, int64, error) {
	if filename == "" {
		return nil, 0, rerror.ErrNotFound
	}

	file, err := f.fs.Open(filename)
	if err != nil {
		if os.IsNotExist(err) {
			return nil, 0, rerror.ErrNotFound
		}
		return nil, 0, rerror.ErrInternalByWithContext(ctx, err)
	}
	info, err := file.Stat()
	if err != nil {
		_ = file.Close()
		return nil, 0, rerror.ErrInternalByWithContext(ctx, err)
	}
	return file, info.Size(), nil
}

func (f *fileRepo) upload(ctx context.Context, filename string, content io.Reader) (int64, error) {
	if filename == "" {
		return 0, gateway.ErrFailedToUploadFile
	}

	if fnd := filepath.Dir(filename); fnd != "" {
		if err := f.fs.MkdirAll(fnd, 0755); err != nil {
			return 0, rerror.ErrInternalByWithContext(ctx, err)
		}
	}

	dest, err := f.fs.Create(filename)
	if err != nil {
		return 0, rerror.ErrInternalByWithContext(ctx, err)
	}
	defer func() {
		_ = dest.Close()
	}()

	size, err := io.Copy(dest, content)
	if err != nil {
		return 0, gateway.ErrFailedToUploadFile
	}

	return size, nil
}

func (f *fileRepo) delete(ctx context.Context, filename string) error {
	if filename == "" {
		return gateway.ErrFailedToUploadFile
	}

	if err := f.fs.RemoveAll(filename); err != nil {
		if os.IsNotExist(err) {
			return nil
		}
		return rerror.ErrInternalByWithContext(ctx, err)
	}
	return nil
}

func getFileURL(base *url.URL, filename string) *url.URL {
	if base == nil {
		return nil
	}

	// https://github.com/golang/go/issues/38351
	b := *base
	b.Path = path.Join(b.Path, filename)
	return &b
}

func newAssetID() string {
	return id.NewAssetID().String()
}

func newWorkflowID() string {
	return id.NewWorkflowID().String()
}

func (f *fileRepo) validateURL(u *url.URL, base *url.URL) bool {
	if u == nil || base == nil {
		return false
	}

	// Handle the case where base path is empty (e.g., https://example.com)
	basePath := base.Path
	if basePath == "" {
		basePath = "/"
	}

	return u.Scheme == base.Scheme &&
		u.Host == base.Host &&
		path.Dir(u.Path) == basePath
}

func (f *fileRepo) IssueUploadAssetLink(_ context.Context, _ gateway.IssueUploadAssetParam) (*gateway.UploadAssetLink, error) {
	return nil, gateway.ErrAssetUploadNotConfigured
}

func (f *fileRepo) WriteCancelFlag(_ context.Context, jobID string) error {
	return afero.WriteFile(f.fs, "cancel/"+jobID, []byte("cancel"), 0644)
}

func (f *fileRepo) CancelFlagURI(jobID string) string {
	return "file://cancel/" + jobID
}
