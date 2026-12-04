package gcs

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"path"
	"strings"
	"time"

	"cloud.google.com/go/storage"
	"github.com/google/uuid"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/pkg/asset"
	"github.com/reearth/reearth-flow/api/pkg/featureview"
	"github.com/reearth/reearth-flow/api/pkg/file"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/workflow"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/rerror"
	"google.golang.org/api/iterator"
)

const (
	gcsArtifactBasePath string = "artifacts"
	gcsAssetBasePath    string = "assets"
	gcsMetadataBasePath string = "metadata"
	gcsWorkflowBasePath string = "workflows"
	gcsActionsBasePath  string = "actions"
	fileSizeLimit       int64  = 1024 * 1024 * 100 // about 100MB
)

type fileRepo struct {
	bucketName string
	base       *url.URL
	// artifactBase is the public base a job's artifacts are served from. It is
	// a separate base because artifacts are served by their own route, so
	// joining an artifact path onto the asset base would address the wrong one.
	artifactBase     *url.URL
	cacheControl     string
	replaceUploadURL bool
	client           *storage.Client
}

func NewFile(bucketName, base, artifactBase string, cacheControl string, replaceUploadURL bool) (gateway.File, error) {
	if bucketName == "" {
		return nil, errors.New("bucket name is empty")
	}

	var u *url.URL
	if base == "" {
		base = fmt.Sprintf("https://storage.googleapis.com/%s", bucketName)
	}

	var err error
	u, err = url.Parse(base)
	if err != nil {
		return nil, errors.New("invalid base URL")
	}

	var au *url.URL
	if artifactBase != "" {
		au, err = url.Parse(artifactBase)
		if err != nil {
			return nil, errors.New("invalid artifact base URL")
		}
	}

	client, err := storage.NewClient(context.Background())
	if err != nil {
		return nil, fmt.Errorf("failed to create GCS client: %w", err)
	}

	repo := &fileRepo{
		bucketName:       bucketName,
		base:             u,
		artifactBase:     au,
		cacheControl:     cacheControl,
		replaceUploadURL: replaceUploadURL,
		client:           client,
	}

	go func() {
		ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
		defer cancel()
		repo.probeSignedURL(ctx)
	}()

	return repo, nil
}

// probeSignedURL issues a throwaway signed URL at startup to catch signing
// misconfiguration (e.g. missing iam.serviceAccounts.signBlob on the runtime
// service account) at deploy time rather than on a user's first upload. It
// never creates an object and must not fail boot. ctx only bounds how long we
// wait: the signing RPC runs in its own goroutine and cloud.google.com/go/storage
// hardcodes its own context for the ADC signing path, so it is not itself bounded.
func (f *fileRepo) probeSignedURL(ctx context.Context) {
	done := make(chan error, 1)
	go func() { done <- f.signProbeURL() }()

	select {
	case err := <-done:
		if err != nil {
			log.Errorfc(ctx, "gcs: startup SignedURL probe failed (bucket=%s): %v -- asset uploads will fail until signing is fixed (check IAM Credentials API and iam.serviceAccounts.signBlob on the runtime service account)", f.bucketName, err)
		}
	case <-ctx.Done():
		log.Errorfc(ctx, "gcs: startup SignedURL probe did not complete before timeout (bucket=%s) -- check IAM Credentials API connectivity", f.bucketName)
	}
}

func (f *fileRepo) signProbeURL() error {
	p := path.Join(gcsAssetBasePath, "___signed_url_probe___")
	_, err := f.bucket().SignedURL(p, &storage.SignedURLOptions{
		Scheme:  storage.SigningSchemeV4,
		Method:  http.MethodPut,
		Expires: time.Now().Add(time.Minute),
	})
	return err
}

func (f *fileRepo) ReadAsset(ctx context.Context, name string) (io.ReadCloser, int64, error) {
	sn := sanitizePath(name)
	if sn == "" {
		return nil, 0, rerror.ErrNotFound
	}
	return f.read(ctx, path.Join(gcsAssetBasePath, sn))
}

func (f *fileRepo) ReadActions(ctx context.Context, name string) (io.ReadCloser, error) {
	sn := sanitizePath(name)
	if sn == "" {
		return nil, rerror.ErrNotFound
	}
	r, _, err := f.read(ctx, path.Join(gcsActionsBasePath, sn))
	return r, err
}

func (f *fileRepo) UploadAsset(ctx context.Context, file *file.File) (*url.URL, int64, error) {
	if file == nil {
		return nil, 0, gateway.ErrInvalidFile
	}
	if file.Size >= fileSizeLimit {
		return nil, 0, gateway.ErrFileTooLarge
	}

	sn := sanitizePath(newAssetID() + path.Ext(file.Path))
	if sn == "" {
		return nil, 0, gateway.ErrInvalidFile
	}

	filename := path.Join(gcsAssetBasePath, sn)
	u := getGCSObjectURL(f.base, filename)
	if u == nil {
		return nil, 0, gateway.ErrInvalidFile
	}

	s, err := f.upload(ctx, filename, file.Content)
	if err != nil {
		return nil, 0, err
	}
	return u, s, nil
}

func (f *fileRepo) UploadedAsset(ctx context.Context, u *asset.Upload) (*file.File, error) {
	sn := sanitizePath(u.UUID() + path.Ext(u.FileName()))
	if sn == "" {
		return nil, gateway.ErrInvalidFile
	}
	p := path.Join(gcsAssetBasePath, sn)
	bucket := f.bucket()
	attrs, err := bucket.Object(p).Attrs(ctx)
	if err != nil {
		return nil, fmt.Errorf("attrs(object=%s): %w", p, err)
	}
	return &file.File{
		Content:     nil,
		Path:        u.FileName(),
		Size:        attrs.Size,
		ContentType: attrs.ContentType,
	}, nil
}

func (f *fileRepo) DeleteAsset(ctx context.Context, u *url.URL) error {
	log.Infofc(ctx, "gcs: asset deleted: %s", u)

	sn := getGCSObjectNameFromURL(f.base, u, gcsAssetBasePath)
	if sn == "" {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, sn)
}

func (f *fileRepo) ReadWorkflow(ctx context.Context, name string) (io.ReadCloser, int64, error) {
	sn := sanitizePath(name)
	if sn == "" {
		return nil, 0, rerror.ErrNotFound
	}
	return f.read(ctx, path.Join(gcsWorkflowBasePath, sn))
}

func (f *fileRepo) UploadWorkflow(ctx context.Context, file *file.File) (*url.URL, error) {
	if file == nil {
		return nil, gateway.ErrInvalidFile
	}

	sn := sanitizePath(newWorkflowID() + path.Ext(file.Path))
	if sn == "" {
		return nil, gateway.ErrInvalidFile
	}

	filename := path.Join(gcsWorkflowBasePath, sn)
	u := getGCSObjectURL(f.base, filename)
	if u == nil {
		return nil, gateway.ErrInvalidFile
	}

	_, err := f.upload(ctx, filename, file.Content)
	if err != nil {
		return nil, err
	}
	return u, nil
}

func (f *fileRepo) RemoveWorkflow(ctx context.Context, u *url.URL) error {
	log.Infofc(ctx, "gcs: workflow deleted: %s", u)

	sn := getGCSObjectNameFromURL(f.base, u, gcsWorkflowBasePath)
	if sn == "" {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, sn)
}

func (f *fileRepo) ReadMetadata(ctx context.Context, name string) (io.ReadCloser, int64, error) {
	sn := sanitizePath(name)
	if sn == "" {
		return nil, 0, rerror.ErrNotFound
	}
	return f.read(ctx, path.Join(gcsMetadataBasePath, sn))
}

func (f *fileRepo) UploadMetadata(ctx context.Context, jobID string, assets []string) (*url.URL, error) {
	metadataFile, err := f.generateMetadata(jobID, assets)
	if err != nil {
		return nil, err
	}

	sn := sanitizePath(metadataFile.Path)
	if sn == "" {
		return nil, gateway.ErrInvalidFile
	}

	filename := path.Join(gcsMetadataBasePath, sn)
	u := getGCSObjectURL(f.base, filename)
	if u == nil {
		return nil, gateway.ErrInvalidFile
	}

	_, err = f.upload(ctx, filename, metadataFile.Content)
	if err != nil {
		return nil, err
	}

	log.Infofc(ctx, "gcs: metadata uploaded: %s with jobID: %s and %d assets", u, jobID, len(assets))
	return u, nil
}

func (f *fileRepo) RemoveMetadata(ctx context.Context, u *url.URL) error {
	log.Infofc(ctx, "gcs: metadata deleted: %s", u)

	sn := getGCSObjectNameFromURL(f.base, u, gcsMetadataBasePath)
	if sn == "" {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, sn)
}

func (f *fileRepo) ReadArtifact(ctx context.Context, name string) (io.ReadCloser, int64, error) {
	sn := sanitizePath(name)
	if sn == "" {
		return nil, 0, rerror.ErrNotFound
	}
	return f.read(ctx, path.Join(gcsArtifactBasePath, sn))
}

func (f *fileRepo) ListJobArtifacts(ctx context.Context, jobID string) ([]string, error) {
	if jobID == "" {
		return nil, gateway.ErrInvalidFile
	}

	bucket := f.bucket()

	prefix := path.Join(gcsArtifactBasePath, jobID, "artifacts/")
	query := &storage.Query{
		Prefix: prefix,
	}

	var files []string
	it := bucket.Objects(ctx, query)
	for {
		attrs, err := it.Next()
		if err == iterator.Done {
			break
		}
		if err != nil {
			log.Errorfc(ctx, "gcs: list artifacts iteration err: %+v\n", err)
			return nil, rerror.ErrInternalByWithContext(ctx, err)
		}

		if strings.HasSuffix(attrs.Name, "/") {
			continue
		}

		url := getGCSObjectURL(f.base, attrs.Name)
		if url != nil {
			files = append(files, url.String())
		}
	}

	return files, nil
}

func (f *fileRepo) GetJobLogURL(jobID string) string {
	logPath := path.Join(gcsArtifactBasePath, jobID, "action-log/all.log")
	url := getGCSObjectURL(f.base, logPath)
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) CheckJobLogExists(ctx context.Context, jobID string) (bool, error) {
	bucket := f.bucket()

	logPath := path.Join(gcsArtifactBasePath, jobID, "action-log/all.log")
	_, err := bucket.Object(logPath).Attrs(ctx)
	if err == storage.ErrObjectNotExist {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}

func (f *fileRepo) GetJobWorkerLogURL(jobID string) string {
	logPath := path.Join(gcsArtifactBasePath, jobID, "worker/worker.log")
	url := getGCSObjectURL(f.base, logPath)
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) CheckJobWorkerLogExists(ctx context.Context, jobID string) (bool, error) {
	bucket := f.bucket()

	logPath := path.Join(gcsArtifactBasePath, jobID, "worker/worker.log")
	_, err := bucket.Object(logPath).Attrs(ctx)
	if err == storage.ErrObjectNotExist {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}

func (f *fileRepo) GetJobUserFacingLogURL(jobID string) string {
	logPath := path.Join(gcsArtifactBasePath, jobID, "user-facing-log/user-facing.log")
	url := getGCSObjectURL(f.base, logPath)
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) CheckJobUserFacingLogExists(ctx context.Context, jobID string) (bool, error) {
	bucket := f.bucket()

	logPath := path.Join(gcsArtifactBasePath, jobID, "user-facing-log/user-facing.log")
	_, err := bucket.Object(logPath).Attrs(ctx)
	if err == storage.ErrObjectNotExist {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}

func (f *fileRepo) GetJobPreviewSchemaURL(jobID string) string {
	schemaPath := path.Join(gcsArtifactBasePath, jobID, "schema/schema-report.json")
	url := getGCSObjectURL(f.base, schemaPath)
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) GetJobPreviewSchemaUploadURI(jobID string) string {
	schemaPath := path.Join(gcsArtifactBasePath, jobID, "schema/schema-report.json")
	return fmt.Sprintf("gs://%s/%s", f.bucketName, schemaPath)
}

func (f *fileRepo) CheckJobPreviewSchemaExists(ctx context.Context, jobID string) (bool, error) {
	bucket := f.bucket()

	schemaPath := path.Join(gcsArtifactBasePath, jobID, "schema/schema-report.json")
	_, err := bucket.Object(schemaPath).Attrs(ctx)
	if err == storage.ErrObjectNotExist {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}

func (f *fileRepo) GetIntermediateDataURL(ctx context.Context, edgeID, jobID string) string {
	intermediateDataPath := path.Join(gcsArtifactBasePath, jobID, "feature-store", edgeID+".jsonl")
	url := getGCSObjectURL(f.base, intermediateDataPath)
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) CheckIntermediateDataExists(ctx context.Context, edgeID, jobID string) (bool, error) {
	bucket := f.bucket()

	intermediateDataPath := path.Join(gcsArtifactBasePath, jobID, "feature-store", edgeID+".jsonl")
	_, err := bucket.Object(intermediateDataPath).Attrs(ctx)
	if err == storage.ErrObjectNotExist {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}

func (f *fileRepo) WriteCancelFlag(ctx context.Context, jobID string) error {
	obj := f.bucket().Object("cancel/" + jobID)
	w := obj.NewWriter(ctx)
	if _, err := w.Write([]byte("cancel")); err != nil {
		_ = w.Close()
		return fmt.Errorf("gcs: write cancel flag: %w", err)
	}
	return w.Close()
}

func (f *fileRepo) CancelFlagURI(jobID string) string {
	return fmt.Sprintf("gs://%s/cancel/%s", f.bucketName, jobID)
}

// helpers
func (f *fileRepo) bucket() *storage.BucketHandle {
	return f.client.Bucket(f.bucketName)
}

func (f *fileRepo) read(ctx context.Context, filename string) (io.ReadCloser, int64, error) {
	if filename == "" {
		return nil, 0, rerror.ErrNotFound
	}

	bucket := f.bucket()

	reader, err := bucket.Object(filename).NewReader(ctx)
	if err != nil {
		if errors.Is(err, storage.ErrObjectNotExist) {
			return nil, 0, rerror.ErrNotFound
		}
		log.Errorfc(ctx, "gcs: read err: %+v\n", err)
		return nil, 0, rerror.ErrInternalByWithContext(ctx, err)
	}

	return reader, reader.Remain(), nil
}

func (f *fileRepo) upload(ctx context.Context, filename string, content io.Reader) (int64, error) {
	if filename == "" {
		return 0, gateway.ErrInvalidFile
	}

	bucket := f.bucket()
	object := bucket.Object(filename)
	if err := object.Delete(ctx); err != nil && !errors.Is(err, storage.ErrObjectNotExist) {
		log.Errorfc(ctx, "gcs: upload delete err: %+v\n", err)
		return 0, gateway.ErrFailedToUploadFile
	}

	writer := object.NewWriter(ctx)
	writer.ObjectAttrs.CacheControl = f.cacheControl

	size, err := io.Copy(writer, content)
	if err != nil {
		log.Errorfc(ctx, "gcs: upload err: %+v\n", err)
		return 0, gateway.ErrFailedToUploadFile
	}

	if err := writer.Close(); err != nil {
		log.Errorfc(ctx, "gcs: upload close err: %+v\n", err)
		return 0, gateway.ErrFailedToUploadFile
	}

	return size, nil
}

func (f *fileRepo) delete(ctx context.Context, filename string) error {
	if filename == "" {
		return gateway.ErrInvalidFile
	}

	bucket := f.bucket()
	object := bucket.Object(filename)
	if err := object.Delete(ctx); err != nil {
		if errors.Is(err, storage.ErrObjectNotExist) {
			return nil
		}

		log.Errorfc(ctx, "gcs: delete err: %+v\n", err)
		return rerror.ErrInternalByWithContext(ctx, err)
	}
	return nil
}

func (f *fileRepo) generateMetadata(jobID string, assets []string) (*file.File, error) {
	artifactBaseUrl := fmt.Sprintf("gs://%s/artifacts", f.bucketName)
	assetBaseUrl := fmt.Sprintf("gs://%s/assets", f.bucketName)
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

func (f *fileRepo) IssueUploadAssetLink(ctx context.Context, param gateway.IssueUploadAssetParam) (*gateway.UploadAssetLink, error) {
	contentType := param.GetOrGuessContentType()
	if err := validateContentEncoding(param.ContentEncoding); err != nil {
		return nil, err
	}

	sn := sanitizePath(param.UUID + path.Ext(param.Filename))
	if sn == "" {
		return nil, gateway.ErrInvalidFile
	}
	p := path.Join(gcsAssetBasePath, sn)

	bucket := f.bucket()
	opt := &storage.SignedURLOptions{
		Scheme:      storage.SigningSchemeV4,
		Method:      http.MethodPut,
		Expires:     param.ExpiresAt,
		ContentType: contentType,
		QueryParameters: map[string][]string{
			"reearth-x-workspace": {param.Workspace},
		},
	}

	var headers []string
	if param.ContentEncoding != "" {
		headers = append(headers, "Content-Encoding: "+param.ContentEncoding)
	}

	if len(headers) > 0 {
		opt.Headers = headers
	}
	uploadURL, err := bucket.SignedURL(p, opt)
	if err != nil {
		// The underlying cause (e.g. IAM signBlob denial) can embed the
		// runtime service account email and project ID, so it's logged
		// here rather than returned to the caller.
		log.Errorfc(ctx, "gcs: SignedURL failed (path=%s, bucket=%s): %v", p, f.bucketName, err)
		return nil, gateway.ErrSignedURLFailed
	}

	return &gateway.UploadAssetLink{
		URL:             f.toPublicUrl(uploadURL),
		ContentType:     contentType,
		ContentLength:   param.ContentLength,
		ContentEncoding: param.ContentEncoding,
		Next:            "",
	}, nil
}

func (f *fileRepo) GetPublicAssetURL(uuid, filename string) (*url.URL, error) {
	sn := sanitizePath(uuid + path.Ext(filename))
	if sn == "" {
		return nil, gateway.ErrInvalidFile
	}
	p := path.Join(gcsAssetBasePath, sn)
	u := getGCSObjectURL(f.base, p)
	if u == nil {
		return nil, gateway.ErrInvalidFile
	}
	return u, nil
}

func (f *fileRepo) toPublicUrl(uploadURL string) string {
	// Replace storage.googleapis.com with custom asset base URL if configured and enabled
	if f.replaceUploadURL && f.base != nil && f.base.Host != "" && f.base.Host != "storage.googleapis.com" {
		parsedURL, err := url.Parse(uploadURL)
		if err == nil {
			parsedURL.Scheme = f.base.Scheme
			parsedURL.Host = f.base.Host
			parsedURL.Path = path.Join(f.base.Path, parsedURL.Path)
			uploadURL = parsedURL.String()
		}
	}
	return uploadURL
}

func getGCSObjectURL(base *url.URL, objectName string) *url.URL {
	if base == nil {
		return nil
	}

	// https://github.com/golang/go/issues/38351
	b := *base
	b.Path = path.Join(b.Path, objectName)
	return &b
}

func getGCSObjectNameFromURL(base, u *url.URL, gcsBasePath string) string {
	if u == nil {
		return ""
	}
	if base == nil {
		base = &url.URL{}
	}
	p := sanitizePath(strings.TrimPrefix(u.Path, "/"))
	if p == "" || u.Host != base.Host || u.Scheme != base.Scheme || !strings.HasPrefix(p, gcsBasePath+"/") {
		return ""
	}

	return p
}

func newAssetID() string {
	return id.NewAssetID().String()
}

func newWorkflowID() string {
	return id.NewWorkflowID().String()
}

// sanitizePath cleans an object name that will be joined onto a base path, and
// returns "" for one that would leave it. Callers treat "" as no such object.
//
// path.Clean alone is no protection here: it keeps a leading "..", which
// path.Join then resolves against the base, so "../workflows/x" joined onto
// "artifacts" reads "workflows/x". The read routes hand client-supplied names
// straight to this.
func sanitizePath(name string) string {
	sn := path.Clean(name)
	if sn == "." || sn == ".." || strings.HasPrefix(sn, "../") {
		return ""
	}
	return sn
}

func validateContentEncoding(ce string) error {
	if ce != "" && ce != "identity" && ce != "gzip" {
		return gateway.ErrUnsupportedContentEncoding
	}
	return nil
}

func IsValidUUID(u string) bool {
	_, err := uuid.Parse(u)
	return err == nil
}

// gcsFeatureViewDir is the directory a view's files live in: alongside the
// feature-store file they were rendered from, under the same job.
const gcsFeatureViewDirName = "feature-view"

// intermediateDataExtensions are the extensions a run writes its
// intermediate data under, in the order they are probed. Which one appears
// depends on WORKER_COMPRESS_INTERMEDIATE_DATA; the compressed form is tried
// first because it is what current deployments produce.
var intermediateDataExtensions = [...]string{".jsonl.zst", ".jsonl"}

func gcsFeatureViewDir(jobID, fileID string) string {
	return path.Join(gcsArtifactBasePath, jobID, gcsFeatureViewDirName, fileID)
}

func (f *fileRepo) gcsURI(objectPath string) string {
	return fmt.Sprintf("gs://%s/%s", f.bucketName, objectPath)
}

func (f *fileRepo) ResolveIntermediateDataURI(ctx context.Context, jobID, fileID string) (string, bool, error) {
	if jobID == "" || fileID == "" {
		return "", false, gateway.ErrInvalidFile
	}

	bucket := f.bucket()
	for _, ext := range intermediateDataExtensions {
		objectPath := path.Join(gcsArtifactBasePath, jobID, "feature-store", fileID+ext)
		_, err := bucket.Object(objectPath).Attrs(ctx)
		if errors.Is(err, storage.ErrObjectNotExist) {
			continue
		}
		if err != nil {
			return "", false, err
		}
		return f.gcsURI(objectPath), true, nil
	}

	return "", false, nil
}

func (f *fileRepo) GetFeatureViewUploadURI(jobID, fileID string) string {
	return f.gcsURI(gcsFeatureViewDir(jobID, fileID))
}

func (f *fileRepo) GetFeatureViewReportUploadURI(jobID, fileID, key string) string {
	return f.gcsURI(path.Join(gcsFeatureViewDir(jobID, fileID), featureview.ReportName(key)))
}

// GetFeatureViewURL resolves against the artifact base rather than the asset
// base, and joins a path relative to the artifacts prefix: the artifact route
// already reads under `artifacts/`, so including it again would look for
// `artifacts/artifacts/...`.
func (f *fileRepo) GetFeatureViewURL(jobID, fileID, name string) string {
	url := getGCSObjectURL(f.artifactBase, path.Join(jobID, gcsFeatureViewDirName, fileID, name))
	if url == nil {
		return ""
	}
	return url.String()
}

func (f *fileRepo) ReadFeatureViewReport(ctx context.Context, jobID, fileID, key string) (io.ReadCloser, error) {
	if jobID == "" || fileID == "" || key == "" {
		return nil, gateway.ErrInvalidFile
	}
	r, _, err := f.read(ctx, path.Join(gcsFeatureViewDir(jobID, fileID), featureview.ReportName(key)))
	return r, err
}

func (f *fileRepo) DeleteFeatureViewReport(ctx context.Context, jobID, fileID, key string) error {
	if jobID == "" || fileID == "" || key == "" {
		return gateway.ErrInvalidFile
	}
	return f.delete(ctx, path.Join(gcsFeatureViewDir(jobID, fileID), featureview.ReportName(key)))
}

func (f *fileRepo) CheckFeatureViewFileExists(ctx context.Context, jobID, fileID, name string) (bool, error) {
	if jobID == "" || fileID == "" || name == "" {
		return false, gateway.ErrInvalidFile
	}
	_, err := f.bucket().Object(path.Join(gcsFeatureViewDir(jobID, fileID), name)).Attrs(ctx)
	if errors.Is(err, storage.ErrObjectNotExist) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	return true, nil
}
