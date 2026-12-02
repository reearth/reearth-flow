package config

import (
	"reflect"
	"strings"
	"testing"
	"time"
)

// TestDefaultOriginsHaveNoDeadGlobs guards against shipping a default origin that
// ygo can never match: the provider compares AllowedOrigins entries by exact
// (case-insensitive) equality or the literal "*", with no glob/suffix support, so
// an entry like "https://*.reearth.dev" is a dead, misleading allow-list line.
func TestDefaultOriginsHaveNoDeadGlobs(t *testing.T) {
	for _, o := range defaultOrigins {
		if o != "*" && strings.Contains(o, "*") {
			t.Errorf("default origin %q contains a glob but ygo matches origins exactly; it can never match", o)
		}
	}
}

func TestLoadDefaults(t *testing.T) {
	clearEnv(t)
	c := Load()

	if c.RedisURL != "redis://127.0.0.1:6379" {
		t.Errorf("RedisURL = %q", c.RedisURL)
	}
	if c.GCSBucketName != "yrs-dev" {
		t.Errorf("GCSBucketName = %q", c.GCSBucketName)
	}
	if c.GCSEndpoint != "" {
		t.Errorf("GCSEndpoint = %q, want empty (real GCS)", c.GCSEndpoint)
	}
	if c.ThriftAuthURL != "http://localhost:8080" {
		t.Errorf("ThriftAuthURL = %q", c.ThriftAuthURL)
	}
	if c.AppEnv != "development" {
		t.Errorf("AppEnv = %q", c.AppEnv)
	}
	if c.WSPort != 8000 {
		t.Errorf("WSPort = %d, want 8000", c.WSPort)
	}
	if c.APISecret != "" {
		t.Errorf("APISecret = %q, want empty", c.APISecret)
	}
	wantOrigins := []string{
		"http://localhost:3000",
		"https://api.flow.test",
		"http://localhost:8000",
		"http://localhost:8080",
	}
	if !reflect.DeepEqual(c.Origins, wantOrigins) {
		t.Errorf("Origins = %#v\n want %#v", c.Origins, wantOrigins)
	}
	if c.MaxConnections != 10000 {
		t.Errorf("MaxConnections = %d, want 10000", c.MaxConnections)
	}
	if c.MaxPeersPerRoom != 256 {
		t.Errorf("MaxPeersPerRoom = %d, want 256", c.MaxPeersPerRoom)
	}
	if c.MaxRooms != 50000 {
		t.Errorf("MaxRooms = %d, want 50000", c.MaxRooms)
	}
}

func TestLoadOverrides(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_REDIS_URL", "redis://redis:6380")
	t.Setenv("REEARTH_FLOW_GCS_BUCKET_NAME", "prod-bucket")
	t.Setenv("REEARTH_FLOW_GCS_ENDPOINT", "http://fake-gcs:4443")
	t.Setenv("REEARTH_FLOW_THRIFT_AUTH_URL", "https://auth.example.com")
	t.Setenv("REEARTH_FLOW_APP_ENV", "production")
	t.Setenv("REEARTH_FLOW_WS_PORT", "9000")
	t.Setenv("REEARTH_FLOW_API_SECRET", "s3cret")
	t.Setenv("REEARTH_FLOW_ORIGINS", "https://a.com, https://b.com ,, https://c.com")
	t.Setenv("REEARTH_FLOW_MAX_CONNECTIONS", "500")
	t.Setenv("REEARTH_FLOW_MAX_PEERS_PER_ROOM", "32")
	t.Setenv("REEARTH_FLOW_MAX_ROOMS", "1000")

	c := Load()
	if c.RedisURL != "redis://redis:6380" {
		t.Errorf("RedisURL = %q", c.RedisURL)
	}
	if c.GCSBucketName != "prod-bucket" {
		t.Errorf("GCSBucketName = %q", c.GCSBucketName)
	}
	if c.GCSEndpoint != "http://fake-gcs:4443" {
		t.Errorf("GCSEndpoint = %q", c.GCSEndpoint)
	}
	if c.ThriftAuthURL != "https://auth.example.com" {
		t.Errorf("ThriftAuthURL = %q", c.ThriftAuthURL)
	}
	if c.AppEnv != "production" {
		t.Errorf("AppEnv = %q", c.AppEnv)
	}
	if c.WSPort != 9000 {
		t.Errorf("WSPort = %d", c.WSPort)
	}
	if c.APISecret != "s3cret" {
		t.Errorf("APISecret = %q", c.APISecret)
	}
	want := []string{"https://a.com", "https://b.com", "https://c.com"}
	if !reflect.DeepEqual(c.Origins, want) {
		t.Errorf("Origins = %#v, want %#v", c.Origins, want)
	}
	if c.MaxConnections != 500 {
		t.Errorf("MaxConnections = %d, want 500", c.MaxConnections)
	}
	if c.MaxPeersPerRoom != 32 {
		t.Errorf("MaxPeersPerRoom = %d, want 32", c.MaxPeersPerRoom)
	}
	if c.MaxRooms != 1000 {
		t.Errorf("MaxRooms = %d, want 1000", c.MaxRooms)
	}
}

func TestEmptyAPISecretTreatedAsUnset(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_API_SECRET", "")
	if got := Load().APISecret; got != "" {
		t.Errorf("APISecret = %q, want empty", got)
	}
}

func TestInvalidWSPortFallsBackToDefault(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_WS_PORT", "not-a-number")
	if got := Load().WSPort; got != 8000 {
		t.Errorf("WSPort = %d, want 8000 fallback", got)
	}
}

func TestOutOfRangeWSPortFallsBackToDefault(t *testing.T) {
	for _, v := range []string{"0", "-1", "99999", "65536"} {
		t.Run(v, func(t *testing.T) {
			clearEnv(t)
			t.Setenv("REEARTH_FLOW_WS_PORT", v)
			if got := Load().WSPort; got != 8000 {
				t.Errorf("WSPort(%q) = %d, want 8000 fallback", v, got)
			}
		})
	}
}

func TestValidWSPortBoundaries(t *testing.T) {
	for _, tc := range []struct {
		in   string
		want int
	}{
		{"1", 1},
		{"65535", 65535},
	} {
		clearEnv(t)
		t.Setenv("REEARTH_FLOW_WS_PORT", tc.in)
		if got := Load().WSPort; got != tc.want {
			t.Errorf("WSPort(%q) = %d, want %d", tc.in, got, tc.want)
		}
	}
}

func TestInvalidCapsFallBackToDefault(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_MAX_CONNECTIONS", "0")
	t.Setenv("REEARTH_FLOW_MAX_PEERS_PER_ROOM", "-5")
	t.Setenv("REEARTH_FLOW_MAX_ROOMS", "nope")
	c := Load()
	if c.MaxConnections != 10000 {
		t.Errorf("MaxConnections = %d, want 10000", c.MaxConnections)
	}
	if c.MaxPeersPerRoom != 256 {
		t.Errorf("MaxPeersPerRoom = %d, want 256", c.MaxPeersPerRoom)
	}
	if c.MaxRooms != 50000 {
		t.Errorf("MaxRooms = %d, want 50000", c.MaxRooms)
	}
}

func TestSlowPeerResyncDefaultAndOverride(t *testing.T) {
	clearEnv(t)
	if c := Load(); !c.SlowPeerResync {
		t.Errorf("SlowPeerResync default = %v, want true", c.SlowPeerResync)
	}

	t.Setenv("REEARTH_FLOW_SLOW_PEER_RESYNC", "false")
	if c := Load(); c.SlowPeerResync {
		t.Errorf("SlowPeerResync with env=false = %v, want false", c.SlowPeerResync)
	}
}

func TestRoomIdleTimeoutDefaultAndOverride(t *testing.T) {
	clearEnv(t)
	if c := Load(); c.RoomIdleTimeout != time.Minute {
		t.Errorf("RoomIdleTimeout default = %v, want 1m", c.RoomIdleTimeout)
	}

	t.Setenv("REEARTH_FLOW_ROOM_IDLE_TIMEOUT", "0")
	if c := Load(); c.RoomIdleTimeout != 0 {
		t.Errorf("RoomIdleTimeout with env=0 = %v, want 0", c.RoomIdleTimeout)
	}
}

func TestOTLPDefaults(t *testing.T) {
	clearEnv(t)
	c := Load()
	if c.OTLPEnabled {
		t.Errorf("OTLPEnabled default = true, want false")
	}
	if c.OTLPExporterType != "otlp" {
		t.Errorf("OTLPExporterType = %q, want otlp", c.OTLPExporterType)
	}
	if c.OTLPSamplingRatio != 1.0 {
		t.Errorf("OTLPSamplingRatio = %v, want 1.0", c.OTLPSamplingRatio)
	}
	if c.OTLPServiceName != "reearth-flow-websocket" {
		t.Errorf("OTLPServiceName = %q", c.OTLPServiceName)
	}
}

func TestOTLPAndAuthOverrides(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_ENABLE_OTLP", "true")
	t.Setenv("REEARTH_FLOW_OTLP_ENDPOINT", "collector:4317")
	t.Setenv("REEARTH_FLOW_GCP_PROJECT_ID", "my-proj")
	t.Setenv("REEARTH_FLOW_SERVICE_NAME", "ws-svc")
	t.Setenv("REEARTH_FLOW_OTEL_EXPORTER_TYPE", "gcp")
	t.Setenv("REEARTH_FLOW_OTEL_SAMPLING_RATIO", "0.25")
	t.Setenv("REEARTH_FLOW_OTEL_BATCH_TIMEOUT", "2s")
	t.Setenv("REEARTH_FLOW_OTEL_MAX_EXPORT_BATCH_SIZE", "256")
	t.Setenv("REEARTH_FLOW_OTEL_MAX_QUEUE_SIZE", "1024")

	c := Load()
	if !c.OTLPEnabled {
		t.Errorf("OTLPEnabled = false")
	}
	if c.OTLPEndpoint != "collector:4317" {
		t.Errorf("OTLPEndpoint = %q", c.OTLPEndpoint)
	}
	if c.GCPProjectID != "my-proj" {
		t.Errorf("GCPProjectID = %q", c.GCPProjectID)
	}
	if c.OTLPServiceName != "ws-svc" {
		t.Errorf("OTLPServiceName = %q", c.OTLPServiceName)
	}
	if c.OTLPExporterType != "gcp" {
		t.Errorf("OTLPExporterType = %q", c.OTLPExporterType)
	}
	if c.OTLPSamplingRatio != 0.25 {
		t.Errorf("OTLPSamplingRatio = %v", c.OTLPSamplingRatio)
	}
	if c.OTLPBatchTimeout.String() != "2s" {
		t.Errorf("OTLPBatchTimeout = %v", c.OTLPBatchTimeout)
	}
	if c.OTLPMaxExportBatchSize != 256 {
		t.Errorf("OTLPMaxExportBatchSize = %d", c.OTLPMaxExportBatchSize)
	}
	if c.OTLPMaxQueueSize != 1024 {
		t.Errorf("OTLPMaxQueueSize = %d", c.OTLPMaxQueueSize)
	}
}

func TestLoadLoggingDefaults(t *testing.T) {
	clearEnv(t) // app env unset ⇒ development ⇒ text
	c := Load()
	if c.LogLevel != "info" {
		t.Errorf("LogLevel = %q, want info", c.LogLevel)
	}
	if c.LogFormat != "text" {
		t.Errorf("LogFormat = %q, want text (dev default)", c.LogFormat)
	}
}

func TestLoadLoggingProductionDefaultsToJSON(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_APP_ENV", "production")
	if got := Load().LogFormat; got != "json" {
		t.Errorf("LogFormat = %q, want json for a non-dev environment", got)
	}
}

func TestLoadLoggingOverrides(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_LOG_LEVEL", "debug")
	t.Setenv("REEARTH_FLOW_LOG_FORMAT", "text")
	t.Setenv("REEARTH_FLOW_APP_ENV", "production")
	c := Load()
	if c.LogLevel != "debug" {
		t.Errorf("LogLevel = %q, want debug", c.LogLevel)
	}
	if c.LogFormat != "text" {
		t.Errorf("LogFormat = %q, want explicit text override even in production", c.LogFormat)
	}
}

// TestAutoVersioningDefaultsAndOverrides pins the 15m/50 defaults and the env
// names, so a typo in either key cannot silently revert to the default.
func TestAutoVersioningDefaultsAndOverrides(t *testing.T) {
	clearEnv(t)
	c := Load()
	if c.AutoVersionEvery != defaultAutoVersionEvery {
		t.Errorf("AutoVersionEvery = %v, want %v", c.AutoVersionEvery, defaultAutoVersionEvery)
	}
	if c.KeepSnapshots != defaultKeepSnapshots {
		t.Errorf("KeepSnapshots = %d, want %d", c.KeepSnapshots, defaultKeepSnapshots)
	}
	if c.KeepUpdates != DefaultKeepUpdates {
		t.Errorf("KeepUpdates = %d, want %d", c.KeepUpdates, DefaultKeepUpdates)
	}

	clearEnv(t)
	t.Setenv("REEARTH_FLOW_AUTO_VERSION_EVERY", "45s")
	t.Setenv("REEARTH_FLOW_KEEP_SNAPSHOTS", "7")
	t.Setenv("REEARTH_FLOW_KEEP_UPDATES", "500")
	c = Load()
	if c.AutoVersionEvery != 45*time.Second {
		t.Errorf("AutoVersionEvery = %v, want 45s", c.AutoVersionEvery)
	}
	if c.KeepSnapshots != 7 {
		t.Errorf("KeepSnapshots = %d, want 7", c.KeepSnapshots)
	}
	if c.KeepUpdates != 500 {
		t.Errorf("KeepUpdates = %d, want 500", c.KeepUpdates)
	}

	// 0 would reach the store as "keep every update" and never trim, so it must
	// fall back to the default rather than survive Load.
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_KEEP_UPDATES", "0")
	if c = Load(); c.KeepUpdates != DefaultKeepUpdates {
		t.Errorf("KeepUpdates = %d for \"0\", want the default %d", c.KeepUpdates, DefaultKeepUpdates)
	}

	// "0" is the documented way to disable auto-versioning and must survive Load.
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_AUTO_VERSION_EVERY", "0")
	if got := Load().AutoVersionEvery; got != 0 {
		t.Errorf("AutoVersionEvery with \"0\" = %v, want 0 (disabled)", got)
	}
}

// TestValidateRejectsBadAutoVersionEvery: an unparseable or negative kill switch
// must fail startup rather than silently leave auto-versioning running.
func TestValidateRejectsBadAutoVersionEvery(t *testing.T) {
	for _, v := range []string{"maybe", "off", "disabled", "15", "-1m", "-1"} {
		clearEnv(t)
		t.Setenv("REEARTH_FLOW_AUTO_VERSION_EVERY", v)
		if err := Load().Validate(); err == nil {
			t.Errorf("Validate() with AUTO_VERSION_EVERY=%q = nil, want an error", v)
		}
	}
	// Valid values, including the documented "0" to disable, must pass.
	for _, v := range []string{"", "0", "0s", "30s", "15m", "1h"} {
		clearEnv(t)
		if v != "" {
			t.Setenv("REEARTH_FLOW_AUTO_VERSION_EVERY", v)
		}
		if err := Load().Validate(); err != nil {
			t.Errorf("Validate() with AUTO_VERSION_EVERY=%q = %v, want nil", v, err)
		}
	}
}

// TestVersionMergeWindowDefaultsAndOverrides pins the 10m default and the env
// name, and keeps "0", which turns folding off.
func TestVersionMergeWindowDefaultsAndOverrides(t *testing.T) {
	clearEnv(t)
	if got := Load().VersionMergeWindow; got != 10*time.Minute {
		t.Errorf("VersionMergeWindow = %v, want 10m", got)
	}
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_VERSION_MERGE_WINDOW", "90s")
	if got := Load().VersionMergeWindow; got != 90*time.Second {
		t.Errorf("VersionMergeWindow = %v, want 90s", got)
	}
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_VERSION_MERGE_WINDOW", "0")
	if got := Load().VersionMergeWindow; got != 0 {
		t.Errorf("VersionMergeWindow with \"0\" = %v, want 0 (folding off)", got)
	}
}

// TestValidateRejectsBadVersionMergeWindow: a value that cannot be read must
// fail startup rather than silently fall back to the default.
func TestValidateRejectsBadVersionMergeWindow(t *testing.T) {
	for _, v := range []string{"maybe", "10", "-1m"} {
		clearEnv(t)
		t.Setenv("REEARTH_FLOW_VERSION_MERGE_WINDOW", v)
		if err := Load().Validate(); err == nil {
			t.Errorf("Validate() with VERSION_MERGE_WINDOW=%q = nil, want an error", v)
		}
	}
	for _, v := range []string{"0", "30s", "10m"} {
		clearEnv(t)
		t.Setenv("REEARTH_FLOW_VERSION_MERGE_WINDOW", v)
		if err := Load().Validate(); err != nil {
			t.Errorf("Validate() with VERSION_MERGE_WINDOW=%q = %v, want nil", v, err)
		}
	}
}

// clearEnv unsets every env var Load reads so a test starts from a clean slate.
func clearEnv(t *testing.T) {
	t.Helper()
	for _, k := range []string{
		"REEARTH_FLOW_LOG_LEVEL",
		"REEARTH_FLOW_VERSION_MERGE_WINDOW",
		"REEARTH_FLOW_LOG_FORMAT",
		"REEARTH_FLOW_REDIS_URL",
		"REEARTH_FLOW_GCS_BUCKET_NAME",
		"REEARTH_FLOW_GCS_ENDPOINT",
		"REEARTH_FLOW_THRIFT_AUTH_URL",
		"REEARTH_FLOW_APP_ENV",
		"REEARTH_FLOW_ORIGINS",
		"REEARTH_FLOW_WS_PORT",
		"REEARTH_FLOW_API_SECRET",
		"REEARTH_FLOW_MAX_CONNECTIONS",
		"REEARTH_FLOW_MAX_PEERS_PER_ROOM",
		"REEARTH_FLOW_MAX_ROOMS",
		"REEARTH_FLOW_ENABLE_OTLP",
		"REEARTH_FLOW_OTLP_ENDPOINT",
		"REEARTH_FLOW_GCP_PROJECT_ID",
		"REEARTH_FLOW_SERVICE_NAME",
		"REEARTH_FLOW_OTEL_EXPORTER_TYPE",
		"REEARTH_FLOW_OTEL_SAMPLING_RATIO",
		"REEARTH_FLOW_OTEL_BATCH_TIMEOUT",
		"REEARTH_FLOW_OTEL_MAX_EXPORT_BATCH_SIZE",
		"REEARTH_FLOW_OTEL_MAX_QUEUE_SIZE",
		"REEARTH_FLOW_SLOW_PEER_RESYNC",
		"REEARTH_FLOW_ROOM_IDLE_TIMEOUT",
		"REEARTH_FLOW_AUTO_VERSION_EVERY",
		"REEARTH_FLOW_KEEP_SNAPSHOTS",
		"REEARTH_FLOW_KEEP_UPDATES",
		"REEARTH_FLOW_COORD_BACKEND",
		"REEARTH_FLOW_PG_URL",
		"REEARTH_FLOW_PG_FANOUT",
		"REEARTH_FLOW_PG_POLL_INTERVAL",
	} {
		t.Setenv(k, "")
	}
}

// ── Coordination backend ─────────────────────────────────────────────────

// TestCoordDefaultsToRedis pins the default backend. Defaulting anywhere else
// would move cross-instance document traffic to a store the environment has not
// provisioned, and — while the Rust server still runs — silently fork documents
// between the two implementations.
func TestCoordDefaultsToRedis(t *testing.T) {
	clearEnv(t)
	c := Load()
	if c.CoordBackend != BackendRedis {
		t.Errorf("CoordBackend = %q, want %q", c.CoordBackend, BackendRedis)
	}
	if err := c.Validate(); err != nil {
		t.Errorf("Validate() on defaults = %v, want nil", err)
	}
}

// TestCoordBackendNormalized: an enum-valued setting must not be case- or
// whitespace-sensitive, or "Postgres" from a Terraform variable fails startup
// for no good reason.
func TestCoordBackendNormalized(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_COORD_BACKEND", "  Postgres ")
	t.Setenv("REEARTH_FLOW_PG_URL", "postgres://localhost/ws")
	c := Load()
	if c.CoordBackend != BackendPostgres {
		t.Errorf("CoordBackend = %q, want %q", c.CoordBackend, BackendPostgres)
	}
	if err := c.Validate(); err != nil {
		t.Errorf("Validate() = %v, want nil", err)
	}
}

func TestCoordValidateRejects(t *testing.T) {
	tests := []struct {
		name string
		env  map[string]string
		want string
	}{
		{
			name: "unknown backend",
			env:  map[string]string{"REEARTH_FLOW_COORD_BACKEND": "memcached"},
			want: "REEARTH_FLOW_COORD_BACKEND",
		},
		{
			name: "postgres without a dsn",
			env:  map[string]string{"REEARTH_FLOW_COORD_BACKEND": "postgres"},
			want: "REEARTH_FLOW_PG_URL",
		},
		{
			name: "postgres with a blank dsn",
			env: map[string]string{
				"REEARTH_FLOW_COORD_BACKEND": "postgres",
				"REEARTH_FLOW_PG_URL":        "   ",
			},
			want: "REEARTH_FLOW_PG_URL",
		},
		{
			name: "unknown fanout",
			env: map[string]string{
				"REEARTH_FLOW_COORD_BACKEND": "postgres",
				"REEARTH_FLOW_PG_URL":        "postgres://localhost/ws",
				"REEARTH_FLOW_PG_FANOUT":     "listen",
			},
			want: "REEARTH_FLOW_PG_FANOUT",
		},
		{
			name: "unparseable poll interval",
			env: map[string]string{
				"REEARTH_FLOW_COORD_BACKEND":    "postgres",
				"REEARTH_FLOW_PG_URL":           "postgres://localhost/ws",
				"REEARTH_FLOW_PG_FANOUT":        "poll",
				"REEARTH_FLOW_PG_POLL_INTERVAL": "50",
			},
			want: "REEARTH_FLOW_PG_POLL_INTERVAL",
		},
		{
			name: "poll interval below the floor",
			env: map[string]string{
				"REEARTH_FLOW_COORD_BACKEND":    "postgres",
				"REEARTH_FLOW_PG_URL":           "postgres://localhost/ws",
				"REEARTH_FLOW_PG_FANOUT":        "poll",
				"REEARTH_FLOW_PG_POLL_INTERVAL": "1ms",
			},
			want: "REEARTH_FLOW_PG_POLL_INTERVAL",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			clearEnv(t)
			for k, v := range tt.env {
				t.Setenv(k, v)
			}
			err := Load().Validate()
			if err == nil {
				t.Fatalf("Validate() = nil, want an error naming %s", tt.want)
			}
			if !strings.Contains(err.Error(), tt.want) {
				t.Errorf("Validate() = %v, want an error naming %s", err, tt.want)
			}
		})
	}
}

// TestHybridPollsSlowly: under hybrid, LISTEN carries the latency and the poll is
// only a backstop for notifications lost with a dropped connection. Defaulting it
// to the fast poll period would spend queries for nothing.
func TestHybridPollsSlowly(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_PG_FANOUT", "hybrid")
	if got := Load().PGPollInterval; got != time.Second {
		t.Errorf("hybrid PGPollInterval = %s, want %s", got, time.Second)
	}

	clearEnv(t)
	t.Setenv("REEARTH_FLOW_PG_FANOUT", "poll")
	if got := Load().PGPollInterval; got != 50*time.Millisecond {
		t.Errorf("poll PGPollInterval = %s, want 50ms", got)
	}
}

// TestNotifyIgnoresPollInterval: notify never reads the interval, so a stale or
// malformed value left in the environment must not block startup.
func TestNotifyIgnoresPollInterval(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_COORD_BACKEND", "postgres")
	t.Setenv("REEARTH_FLOW_PG_URL", "postgres://localhost/ws")
	t.Setenv("REEARTH_FLOW_PG_FANOUT", "notify")
	t.Setenv("REEARTH_FLOW_PG_POLL_INTERVAL", "not-a-duration")
	if err := Load().Validate(); err != nil {
		t.Errorf("Validate() = %v, want nil (notify does not poll)", err)
	}
}

// TestMemoryNeedsNoStore: the memory backend exists to remove the external store
// entirely, so it must validate with neither a Redis URL nor a DSN.
func TestMemoryNeedsNoStore(t *testing.T) {
	clearEnv(t)
	t.Setenv("REEARTH_FLOW_COORD_BACKEND", "memory")
	if err := Load().Validate(); err != nil {
		t.Errorf("Validate() = %v, want nil", err)
	}
}
