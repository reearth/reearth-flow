package gcs

import (
	"context"

	"github.com/reearth/reearth-flow/websocket-go/internal/versions"
)

// VersionStore stores versions as attributed snapshots.
type VersionStore struct {
	a *Adapter
	// keep bounds retained snapshots per class (see trimSnapshots).
	keep int
}

// Versions returns the adapter as a versions.Snapshots, keeping at most keep
// automatic versions and keep versions saved on request (see trimSnapshots).
func (a *Adapter) Versions(keep int) *VersionStore {
	return &VersionStore{a: a, keep: keep}
}

var _ versions.Snapshots = (*VersionStore)(nil)

// Save stores v and then trims the snapshots of its class. A failed trim is
// logged: the version is stored, and the next save trims again.
func (s *VersionStore) Save(ctx context.Context, room string, v versions.Version) (int64, error) {
	id, err := s.a.SaveAttributedSnapshot(ctx, room, v.Label, v.State, v.Attribution)
	if err != nil {
		return 0, err
	}
	s.trim(ctx, room, v.Label)
	return id, nil
}

// trim trims the snapshots of the class a version labelled label belongs to.
// A failed trim is logged: the version is stored, and the next write trims
// again.
func (s *VersionStore) trim(ctx context.Context, room, label string) {
	class := classVersion
	if versions.IsAutomatic(label) {
		class = classAuto
	}
	if err := s.a.trimSnapshots(ctx, room, class, s.keep); err != nil {
		s.a.log.Warn("trimming old versions failed", "room", room, "label", label, "err", err)
	}
}

// Latest returns room's newest version; ok is false when it has none.
func (s *VersionStore) Latest(ctx context.Context, room string) (versions.StoredVersion, bool, error) {
	return s.a.LatestVersion(ctx, room)
}

// Attribute replaces the attribution of room's snapshot id.
func (s *VersionStore) Attribute(ctx context.Context, room string, id int64, a versions.Attribution) error {
	return s.a.AttributeSnapshot(ctx, room, id, a)
}

// Replace overwrites room's version id with v, keeping its id; see
// Adapter.ReplaceAttributedSnapshot. It then trims v's class like Save: the
// row count is unchanged, but closing an automatic row as a save moves it into
// the class of saves.
func (s *VersionStore) Replace(ctx context.Context, room string, id int64, v versions.Version) error {
	if err := s.a.ReplaceAttributedSnapshot(ctx, room, id, v.Label, v.State, v.Attribution, v.FirstSavedAt); err != nil {
		return err
	}
	s.trim(ctx, room, v.Label)
	return nil
}
