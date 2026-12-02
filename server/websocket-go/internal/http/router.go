package http

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"log/slog"
	"net/http"
	"strconv"
	"time"

	"github.com/reearth/ygo/persistence"

	"github.com/reearth/reearth-flow/websocket-go/internal/docid"
	"github.com/reearth/reearth-flow/websocket-go/internal/versions"
)

// defaultKeepUpdates is the retention the cleanup routes fall back to when Deps
// carries none, which production never does: main passes config.KeepUpdates,
// whose own default is config.DefaultKeepUpdates. Spelt out rather than
// imported, to keep this package independent of the config package.
//
// It matters that it is not lower than the retention ygo's unload compaction
// uses, or whichever ran last would silently undo the other. These routes kept
// 10 while the unload compaction keeps 300, so one admin cleanup discarded all
// but 10 of the entries the recovery view lists. Never 0, which reaches the
// store as "keep every update".
const defaultKeepUpdates = 300

// ErrNotFound signals a missing document. The Load handler maps it to 404.
var ErrNotFound = errors.New("document not found")

// notRebuildable is reported by a store that cannot reconstruct a version
// because its update log was compacted past it. Matched by method rather than by
// sentinel so this package keeps no dependency on the storage implementation.
type notRebuildable interface{ NotRebuildable() bool }

// rollbackInProgress is reported by a store that will not read a room while a
// rollback of it is unfinished and its writer still holds the lock.
type rollbackInProgress interface{ RollbackInProgress() bool }

// retryLater reports whether err is transient in that way. A refused rebuild is
// final; this is not, so it answers 503 rather than 409.
func retryLater(err error) bool {
	var ri rollbackInProgress
	return errors.As(err, &ri) && ri.RollbackInProgress()
}

const msgRollbackInProgress = "a restore of this project is in progress, try again shortly"

// rebuildRefused reports whether err is a store refusing to rebuild a version.
// It is a conflict with the stored history, not a server fault, so the handlers
// answer 409 rather than 500.
func rebuildRefused(err error) bool {
	var nr notRebuildable
	return errors.As(err, &nr) && nr.NotRebuildable()
}

// LoadResult is the latest merged state of a room.
type LoadResult struct {
	Update    []byte
	Version   uint64
	UpdatedAt time.Time
}

// VersionInfo is one history entry's metadata.
type VersionInfo struct {
	Version   uint64
	UpdatedAt time.Time
}

// DocStore is the persistence surface the HTTP handlers consume; the production
// impl adapts the GCS adapter (see adapt.go).
type DocStore interface {
	// Load returns the latest merged state. ErrNotFound ⇒ 404.
	Load(ctx context.Context, room string) (LoadResult, error)
	// ListVersions returns history metadata newest-first.
	ListVersions(ctx context.Context, room string) ([]VersionInfo, error)
	// GetUpdate returns the single (non-cumulative) v1 update at version v.
	GetUpdate(ctx context.Context, room string, v uint64) ([]byte, VersionInfo, bool, error)
	// MaterializeAt rebuilds the full state at v.
	MaterializeAt(ctx context.Context, room string, v uint64) ([]byte, error)
	// RebuildableVersions reports which versions MaterializeAt can rebuild.
	RebuildableVersions(ctx context.Context, room string, versions []uint64) (map[uint64]bool, error)
	// Rollback rebuilds v and publishes it as the room's state, calling
	// beforePublish (if set) once in between, and returns the rebuilt state. A
	// rebuild and a separate publish would let another rollback commit between
	// them, so the store does both and refuses that race as retryable.
	Rollback(ctx context.Context, room string, v uint64, beforePublish func()) ([]byte, error)
	// Flush forces a GCS snapshot of the room's current state.
	Flush(ctx context.Context, room string) error
	// (No CaptureSnapshot: the snapshot endpoint is read-only.)
	// Copy duplicates src's persisted state into dst.
	Copy(ctx context.Context, dst, src string) error
	// Import applies a raw v1 update as a new version; returns the new version.
	Import(ctx context.Context, room string, data []byte) (uint64, error)
	// Compact keeps at most `keep` update generations.
	Compact(ctx context.Context, room string, keep int) (int, error)
	// Delete removes ALL persisted state for room.
	Delete(ctx context.Context, room string) error
	// CleanupAll runs Compact(keep) across every known document.
	CleanupAll(ctx context.Context, keep int) (int, error)
	// ListSnapshots returns the room's labelled snapshots newest-first. A store
	// without snapshot support returns an empty slice, not an error.
	ListSnapshots(ctx context.Context, room string) ([]SnapshotItem, error)
	// GetSnapshotState returns one snapshot's V1 state. persistence.ErrSnapshotNotFound ⇒ 404.
	GetSnapshotState(ctx context.Context, room string, id int64) ([]byte, error)
	// SaveSnapshot captures the room's current state as a new labelled snapshot.
	SaveSnapshot(ctx context.Context, room, label string) (int64, error)
}

// Signaler writes server-owned state into a live room: metadata.rollbackInProgress
// so UI clients hide the canvas during a rollback, and the project lock so peers
// connected before a lock lose write access. Optional (nil ⇒ no-op).
type Signaler interface {
	SignalRollback(ctx context.Context, room string, inProgress bool) error
	SignalLock(ctx context.Context, room string, locked bool, at time.Time) error
}

// Versioner saves a room's document as a version when users changed it.
type Versioner interface {
	SaveVersion(ctx context.Context, room, label string) (versions.Result, error)
}

// Deps are the router's collaborators.
type Deps struct {
	Store     DocStore
	Signaler  Signaler  // optional
	Versioner Versioner // optional: without it, POST .../versions answers 501
	Logger    *slog.Logger
	// KeepUpdates is the update-object retention the cleanup routes trim to.
	// Below 1 selects defaultKeepUpdates; pass config.Config.KeepUpdates so the
	// routes and ygo's unload compaction share one retention.
	KeepUpdates int
}

type router struct {
	store       DocStore
	signaler    Signaler
	versioner   Versioner
	log         *slog.Logger
	keepUpdates int
}

// NewRouter builds the HTTP document API. It does NOT apply the X-API-Secret
// middleware — wrap the returned handler with RequireAPISecret at the edge.
func NewRouter(d Deps) http.Handler {
	r := &router{store: d.Store, signaler: d.Signaler, versioner: d.Versioner, log: d.Logger, keepUpdates: d.KeepUpdates}
	if r.log == nil {
		r.log = slog.Default()
	}
	if r.keepUpdates < 1 {
		r.keepUpdates = defaultKeepUpdates
	}
	mux := http.NewServeMux()
	mux.HandleFunc("GET /api/document/{id}", r.getLatest)
	mux.HandleFunc("GET /api/document/{id}/history", r.getHistory)
	mux.HandleFunc("GET /api/document/{id}/history/metadata", r.getHistoryMetadata)
	mux.HandleFunc("GET /api/document/{id}/history/version/{version}", r.getHistoryByVersion)
	mux.HandleFunc("POST /api/document/{id}/rollback", r.rollback)
	mux.HandleFunc("POST /api/document/{id}/flush", r.flush)
	mux.HandleFunc("POST /api/document/{id}/lock", r.lock)
	mux.HandleFunc("POST /api/document/snapshot", r.createSnapshot)
	mux.HandleFunc("POST /api/document/{id}/{source}/copy", r.copyDocument)
	mux.HandleFunc("POST /api/document/{id}/import", r.importDocument)
	mux.HandleFunc("POST /api/document/{id}/cleanup", r.cleanupUpdates)
	mux.HandleFunc("GET /api/document/{id}/snapshots", r.getSnapshots)
	mux.HandleFunc("POST /api/document/{id}/snapshots", r.postSnapshot)
	mux.HandleFunc("POST /api/document/{id}/versions", r.postVersion)
	mux.HandleFunc("GET /api/document/{id}/snapshots/{sid}", r.getSnapshotState)
	mux.HandleFunc("DELETE /api/document/{id}", r.deleteDocument)
	mux.HandleFunc("POST /api/admin/cleanup", r.adminCleanup)
	return mux
}

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(v)
}

func writeErr(w http.ResponseWriter, code int, msg string) {
	writeJSON(w, code, errorResponse{Error: msg})
}

// fail logs the underlying cause of a 500 at ERROR (so it is never lost behind
// the generic client message) and writes the response. args are extra slog
// key/value context, e.g. "doc", id.
func (r *router) fail(w http.ResponseWriter, msg string, err error, args ...any) {
	r.log.Error(msg, append(args, "err", err)...)
	writeErr(w, http.StatusInternalServerError, msg)
}

func (r *router) getLatest(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	res, err := r.store.Load(req.Context(), id)
	if errors.Is(err, ErrNotFound) {
		writeErr(w, http.StatusNotFound, "document not found")
		return
	}
	if err != nil {
		r.fail(w, "load failed", err, "doc", id)
		return
	}
	writeJSON(w, http.StatusOK, DocumentResponse{
		ID:        id,
		Timestamp: res.UpdatedAt.Format(time.RFC3339),
		Updates:   res.Update,
		Version:   res.Version,
	})
}

func (r *router) getHistory(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	versions, err := r.store.ListVersions(req.Context(), id)
	if err == nil {
		versions, err = r.rebuildable(req.Context(), id, versions)
	}
	if retryLater(err) {
		writeErr(w, http.StatusServiceUnavailable, msgRollbackInProgress)
		return
	}
	if err != nil {
		r.fail(w, "history failed", err, "doc", id)
		return
	}
	items := make([]DocumentResponse, 0, len(versions))
	for _, v := range versions {
		b, meta, ok, err := r.store.GetUpdate(req.Context(), id, v.Version)
		if err != nil {
			r.fail(w, "history failed", err, "doc", id)
			return
		}
		if !ok {
			continue
		}
		items = append(items, DocumentResponse{
			ID:        id,
			Timestamp: meta.UpdatedAt.Format(time.RFC3339),
			Updates:   b,
			Version:   v.Version,
		})
	}
	writeJSON(w, http.StatusOK, items)
}

func (r *router) getHistoryMetadata(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	versions, err := r.store.ListVersions(req.Context(), id)
	if err == nil {
		versions, err = r.rebuildable(req.Context(), id, versions)
	}
	if retryLater(err) {
		writeErr(w, http.StatusServiceUnavailable, msgRollbackInProgress)
		return
	}
	if err != nil {
		r.fail(w, "history metadata failed", err, "doc", id)
		return
	}
	items := make([]HistoryMetadataItem, 0, len(versions))
	for _, v := range versions {
		items = append(items, HistoryMetadataItem{
			Version:   v.Version,
			Timestamp: v.UpdatedAt.Format(time.RFC3339),
		})
	}
	writeJSON(w, http.StatusOK, items)
}

// rebuildable keeps only the versions the store can rebuild exactly, so the
// recovery list offers nothing that preview and rollback would then refuse.
func (r *router) rebuildable(ctx context.Context, id string, versions []VersionInfo) ([]VersionInfo, error) {
	vs := make([]uint64, len(versions))
	for i, v := range versions {
		vs[i] = v.Version
	}
	ok, err := r.store.RebuildableVersions(ctx, id, vs)
	if err != nil {
		return nil, err
	}
	out := make([]VersionInfo, 0, len(versions))
	for _, v := range versions {
		if ok[v.Version] {
			out = append(out, v)
		}
	}
	return out, nil
}

func (r *router) getHistoryByVersion(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	v, err := strconv.ParseUint(req.PathValue("version"), 10, 64)
	if err != nil {
		writeErr(w, http.StatusBadRequest, "invalid version")
		return
	}
	b, meta, ok, err := r.store.GetUpdate(req.Context(), id, v)
	if err != nil {
		r.fail(w, "history version failed", err, "doc", id, "version", v)
		return
	}
	if !ok {
		writeErr(w, http.StatusNotFound, "version not found")
		return
	}
	writeJSON(w, http.StatusOK, DocumentResponse{
		ID:        id,
		Timestamp: meta.UpdatedAt.Format(time.RFC3339),
		Updates:   b,
		Version:   v,
	})
}

// RollbackSnapshotLabel labels the snapshot a rollback takes of the state it
// replaces. It matches the editor's label for the snapshot before a restore.
const RollbackSnapshotLabel = "Before restore"

// rollback rebuilds state at the target version and prunes updates > target,
// bracketing the prune with rollbackInProgress (set → prune → clear). The PATH
// id and BODY version are authoritative.
func (r *router) rollback(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	var body RollbackRequest
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	ctx := req.Context()
	// The rollback prunes the update log above its target, and the version
	// history may hold the state it replaces only in an automatic row that later
	// versions fold into. Snapshot that state first, as the editor's own restore
	// does: it stays restorable, and the open automatic row is closed. A store
	// without snapshots keeps no versions to protect.
	if _, err := r.store.SaveSnapshot(ctx, id, RollbackSnapshotLabel); err != nil && !errors.Is(err, persistence.ErrSnapshotsUnsupported) {
		if retryLater(err) {
			writeErr(w, http.StatusServiceUnavailable, msgRollbackInProgress)
			return
		}
		r.fail(w, "snapshot before rollback failed", err, "doc", id, "version", body.Version)
		return
	}
	// The live room is flagged only once the rebuild succeeded, right before the
	// store publishes it.
	signaled := false
	rolledBack, err := r.store.Rollback(ctx, id, body.Version, func() {
		r.signal(ctx, id, true)
		signaled = true
	})
	if signaled {
		// Always clear the flag, even on prune failure or client disconnect:
		// WithoutCancel keeps the clear off client liveness (else the canvas stays
		// hidden until the room next reloads).
		defer r.signal(context.WithoutCancel(ctx), id, false)
	}
	if retryLater(err) {
		writeErr(w, http.StatusServiceUnavailable, msgRollbackInProgress)
		return
	}
	// Refused before the prune: the rebuild would be a fragment, and publishing
	// writes it over doc_v2 and deletes the log above the target. Failing the
	// restore is recoverable, destroying the history above it is not.
	if rebuildRefused(err) {
		r.log.Warn("rollback refused: the update log was compacted past the target version",
			"doc", id, "version", body.Version, "err", err)
		writeErr(w, http.StatusConflict, "this version can no longer be restored")
		return
	}
	if err != nil {
		msg := "rollback materialize failed"
		if signaled {
			msg = "rollback prune failed"
		}
		r.fail(w, msg, err, "doc", id, "version", body.Version)
		return
	}
	// Return the full rolled-back document, matching the Rust server's
	// DocumentResponse. The API-server client decodes `updates` to render the
	// rolled-back state; a bare {status,version} would silently no-op the UI.
	writeJSON(w, http.StatusOK, DocumentResponse{
		ID:        id,
		Timestamp: time.Now().UTC().Format(time.RFC3339),
		Updates:   rolledBack,
		Version:   body.Version,
	})
}

// signal toggles rollbackInProgress on the live room. A nil signaler is a no-op;
// errors are logged, not surfaced.
func (r *router) signal(ctx context.Context, room string, inProgress bool) {
	if r.signaler == nil {
		return
	}
	if err := r.signaler.SignalRollback(ctx, room, inProgress); err != nil {
		r.log.Warn("rollback signal failed", "room", room, "inProgress", inProgress, "err", err)
	}
}

// lock records a project lock change in the live room, if any instance holds it.
func (r *router) lock(w http.ResponseWriter, req *http.Request) {
	room := docid.Normalize(req.PathValue("id"))
	if room == "" {
		writeErr(w, http.StatusBadRequest, "doc id required")
		return
	}
	var body LockRequest
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	if body.ChangedAt <= 0 {
		writeErr(w, http.StatusBadRequest, "changedAt required")
		return
	}
	if r.signaler != nil {
		if err := r.signaler.SignalLock(req.Context(), room, body.Locked, time.UnixMilli(body.ChangedAt)); err != nil {
			r.fail(w, "lock signal failed", err, "doc", room, "locked", body.Locked)
			return
		}
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
}

func (r *router) flush(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	if err := r.store.Flush(req.Context(), id); err != nil {
		r.fail(w, "flush failed", err, "doc", id)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
}

// createSnapshot is READ-ONLY: it materializes the state at the requested
// version and returns it without persisting. The `name` field is accepted but unused.
func (r *router) createSnapshot(w http.ResponseWriter, req *http.Request) {
	var body CreateSnapshotRequest
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	if body.DocID == "" {
		writeErr(w, http.StatusBadRequest, "doc_id required")
		return
	}
	state, err := r.store.MaterializeAt(req.Context(), body.DocID, body.Version)
	if retryLater(err) {
		writeErr(w, http.StatusServiceUnavailable, msgRollbackInProgress)
		return
	}
	// Same refusal as rollback: a snapshot of a fragment would be stored as if it
	// were that version.
	if rebuildRefused(err) {
		r.log.Warn("snapshot refused: the update log was compacted past the target version",
			"doc", body.DocID, "version", body.Version, "err", err)
		writeErr(w, http.StatusConflict, "this version can no longer be captured")
		return
	}
	if err != nil {
		r.fail(w, "snapshot materialize failed", err, "doc", body.DocID, "version", body.Version)
		return
	}
	writeJSON(w, http.StatusOK, DocumentResponse{
		ID:        body.DocID,
		Timestamp: time.Now().UTC().Format(time.RFC3339),
		Updates:   state,
		Version:   body.Version,
	})
}

func (r *router) copyDocument(w http.ResponseWriter, req *http.Request) {
	dst := req.PathValue("id")
	src := req.PathValue("source")
	if err := r.store.Copy(req.Context(), dst, src); err != nil {
		r.fail(w, "copy failed", err, "dst", dst, "src", src)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "ok"})
}

func (r *router) importDocument(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	var body ImportRequest
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	version, err := r.store.Import(req.Context(), id, body.Data)
	if err != nil {
		r.fail(w, "import failed", err, "doc", id)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"status": "ok", "version": version})
}

func (r *router) cleanupUpdates(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	deleted, err := r.store.Compact(req.Context(), id, r.keepUpdates)
	if err != nil {
		r.fail(w, "cleanup failed", err, "doc", id)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"status": "ok", "deleted": deleted})
}

// getSnapshots lists the room's labelled snapshots, newest first. An unknown
// or empty room yields an empty JSON array, not an error.
func (r *router) getSnapshots(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	items, err := r.store.ListSnapshots(req.Context(), id)
	if err != nil {
		r.fail(w, "list snapshots failed", err, "doc", id)
		return
	}
	if items == nil {
		// Guard the wire contract regardless of the DocStore impl: an unknown
		// or snapshot-less room must render as `[]`, never JSON null.
		items = []SnapshotItem{}
	}
	writeJSON(w, http.StatusOK, items)
}

// maxSnapshotLabel bounds the user-supplied label. GCS custom object metadata
// caps at 8 KiB per object, and the label is written there; without a bound an
// oversized label fails deep in the storage layer as an opaque 500, after the
// snapshot id counter has already been consumed.
const maxSnapshotLabel = 256

// postSnapshot captures the room's current state as a labelled snapshot.
func (r *router) postSnapshot(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	var body SaveSnapshotRequest
	// The label is optional, so an absent body is fine — but a MALFORMED body is
	// not. Silently ignoring a decode error loses the label the user typed and
	// still reports success, leaving them with an unnamed version and no error.
	// Every other POST handler here 400s on a bad body; match them.
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil && !errors.Is(err, io.EOF) {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	if len(body.Label) > maxSnapshotLabel {
		writeErr(w, http.StatusBadRequest, "label too long")
		return
	}
	sid, err := r.store.SaveSnapshot(req.Context(), id, body.Label)
	if errors.Is(err, persistence.ErrSnapshotsUnsupported) {
		// A backend without snapshot support is a permanent deployment fact, not
		// a server fault: 501, and not logged at ERROR on every click.
		writeErr(w, http.StatusNotImplemented, "snapshots not supported by this backend")
		return
	}
	if err != nil {
		r.fail(w, "save snapshot failed", err, "doc", id)
		return
	}
	// SaveSnapshot reports "nothing worth versioning" as (0, nil). Snapshot ids
	// start at 1, so 0 names no object: returning 200 with id 0 would tell the
	// client a snapshot exists when none does, and it would show up as a phantom
	// version row that vanishes on refetch. Reachable by the most ordinary path
	// there is — Save version on a project with no edits yet.
	if sid == 0 {
		writeErr(w, http.StatusConflict, "nothing to snapshot: document is empty")
		return
	}
	writeJSON(w, http.StatusOK, SnapshotItem{ID: sid, Label: body.Label, Contributors: []string{}})
}

// postVersion saves the room as a version if users changed it since its last
// one. Unlike POST .../snapshots, an unchanged room saves nothing: the answer
// is {"saved":false}.
func (r *router) postVersion(w http.ResponseWriter, req *http.Request) {
	if r.versioner == nil {
		writeErr(w, http.StatusNotImplemented, "versions not supported by this server")
		return
	}
	room := docid.Normalize(req.PathValue("id"))
	if room == "" {
		writeErr(w, http.StatusBadRequest, "doc id required")
		return
	}
	var body SaveVersionRequest
	if err := json.NewDecoder(req.Body).Decode(&body); err != nil {
		writeErr(w, http.StatusBadRequest, "invalid body")
		return
	}
	if body.Label == "" {
		writeErr(w, http.StatusBadRequest, "label required")
		return
	}
	if len(body.Label) > maxSnapshotLabel {
		writeErr(w, http.StatusBadRequest, "label too long")
		return
	}
	res, err := r.versioner.SaveVersion(req.Context(), room, body.Label)
	if errors.Is(err, persistence.ErrSnapshotsUnsupported) {
		// As for POST .../snapshots: a deployment fact, not a server fault.
		writeErr(w, http.StatusNotImplemented, "snapshots not supported by this backend")
		return
	}
	if errors.Is(err, versions.ErrBusy) {
		writeErr(w, http.StatusConflict, "another save of this document is in progress")
		return
	}
	if err != nil && !res.Saved {
		r.fail(w, "save version failed", err, "doc", room)
		return
	}
	if err != nil {
		// The version stands; only refreshing the checkpoint after it failed.
		r.log.Warn("version saved but checkpoint refresh failed", "doc", room, "err", err)
	}
	writeJSON(w, http.StatusOK, SaveVersionResponse{Saved: res.Saved, SnapshotID: res.SnapshotID})
}

// getSnapshotState returns one snapshot's V1 state for preview or restore.
func (r *router) getSnapshotState(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	sid, err := strconv.ParseInt(req.PathValue("sid"), 10, 64)
	if err != nil || sid < 1 {
		// Ids are allocated from 1 up, so 0 and negatives can never match; reject
		// them here rather than reporting a misleading 404.
		writeErr(w, http.StatusBadRequest, "invalid snapshot id")
		return
	}
	state, err := r.store.GetSnapshotState(req.Context(), id, sid)
	if errors.Is(err, persistence.ErrSnapshotsUnsupported) {
		// Distinct from 404: the snapshot is not missing, the feature is absent.
		writeErr(w, http.StatusNotImplemented, "snapshots not supported by this backend")
		return
	}
	if errors.Is(err, persistence.ErrSnapshotNotFound) {
		writeErr(w, http.StatusNotFound, "snapshot not found")
		return
	}
	if err != nil {
		r.fail(w, "get snapshot state failed", err, "doc", id)
		return
	}
	writeJSON(w, http.StatusOK, SnapshotStateResponse{ID: id, SnapshotID: sid, Updates: state})
}

func (r *router) deleteDocument(w http.ResponseWriter, req *http.Request) {
	id := req.PathValue("id")
	if err := r.store.Delete(req.Context(), id); err != nil {
		r.fail(w, "delete failed", err, "doc", id)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (r *router) adminCleanup(w http.ResponseWriter, req *http.Request) {
	deleted, err := r.store.CleanupAll(req.Context(), r.keepUpdates)
	if err != nil {
		r.fail(w, "admin cleanup failed", err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"status": "ok", "deleted": deleted})
}
