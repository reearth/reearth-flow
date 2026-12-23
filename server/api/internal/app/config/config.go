package config

import (
	"net/url"
	"os"
	"strings"
	"time"

	"github.com/joho/godotenv"
	"github.com/k0kubun/pp/v3"
	"github.com/kelseyhightower/envconfig"
	"github.com/reearth/reearthx/appx"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/mailer"
	"github.com/samber/lo"
)

const configPrefix = "REEARTH_FLOW"

func init() {
	pp.Default.SetColoringEnabled(false)
}

type (
	Mailer mailer.Mailer
	Config struct {
		AuthSrv       AuthSrvConfig     `pp:",omitempty"`
		Web_Config    JSON              `pp:",omitempty"`
		Web           map[string]string `pp:",omitempty"`
		Auth_ALG      *string           `pp:",omitempty"`
		Auth_TTL      *int              `pp:",omitempty"`
		Auth_ClientID *string           `pp:",omitempty"`
		Auth_JWKSURI  *string           `pp:",omitempty"`

		mailer.Config
		Auth0   Auth0Config   `pp:",omitempty"`
		Cognito CognitoConfig `pp:",omitempty"`

		// storage
		GCS GCSConfig `pp:",omitempty"`
		S3  S3Config  `pp:",omitempty"`

		AccountsApiHost string `envconfig:"REEARTH_ACCOUNTS_API_HOST" pp:",omitempty"`
		AssetBaseURL    string `default:"http://localhost:8080/assets"`
		// ArtifactBaseURL is the public base a job's artifacts are served from.
		// Unset, it is the /artifacts route on this API (Host + "/artifacts");
		// set it only when a CDN fronts that route. Feature views are addressed
		// through it.
		ArtifactBaseURL string `pp:",omitempty"`
		// DB is the accounts Mongo; Flow's own data is in DB_PG.
		DB              string `default:"mongodb://localhost"`
		DB_Account      string `pp:",omitempty"`
		DB_PG           string `pp:",omitempty"`
		GCPProject      string `envconfig:"GOOGLE_CLOUD_PROJECT" pp:",omitempty"`
		GCPRegion       string `envconfig:"GOOGLE_CLOUD_REGION" pp:",omitempty"`
		Host            string `default:"http://localhost:8080"`
		Host_Web        string `pp:",omitempty"`
		Port            string `default:"8080"`
		Profiler        string `pp:",omitempty"`
		ServerHost      string `pp:",omitempty"`
		SharedPath      string `default:"shared"`
		SignupSecret    string `pp:",omitempty"`
		Tracer          string `pp:",omitempty"`
		Tracer_Endpoint string `default:"localhost:4317" pp:",omitempty"`
		Web_FaviconURL  string `pp:",omitempty"`
		Web_Title       string `pp:",omitempty"`
		WorkflowBaseURL string `default:"http://localhost:8080/workflows"`

		// log
		Redis_URL string `pp:",omitempty"`
		// Live_Backend selects where job live data is read from: "redis" or "postgres" (via DB_PG).
		Live_Backend string `default:"redis"`

		Auth_ISS                               string `pp:",omitempty"`
		Auth_AUD                               string `pp:",omitempty"`
		Scheduler_SAEmail                      string `envconfig:"SCHEDULER_SA_EMAIL" pp:",omitempty"`
		JobCompletePush_SAEmail                string `envconfig:"JOB_COMPLETE_PUSH_SA_EMAIL" pp:",omitempty"`
		Worker_BatchSAEmail                    string `envconfig:"WORKER_BATCH_SA_EMAIL" pp:",omitempty"`
		Worker_BinaryPath                      string `envconfig:"WORKER_BINARY_PATH" default:"reearth-flow-worker" pp:",omitempty"`
		Worker_BootDiskSizeGB                  string `envconfig:"WORKER_BOOT_DISK_SIZE_GB" default:"50" pp:",omitempty"`
		Worker_BootDiskType                    string `envconfig:"WORKER_BOOT_DISK_TYPE" default:"pd-balanced" pp:",omitempty"`
		Worker_ChannelBufferSize               string `envconfig:"WORKER_CHANNEL_BUFFER_SIZE" default:"256" pp:",omitempty"`
		Worker_ComputeCpuMilli                 string `envconfig:"WORKER_COMPUTE_CPU_MILLI" default:"2000" pp:",omitempty"`
		Worker_ComputeMemoryMib                string `envconfig:"WORKER_COMPUTE_MEMORY_MIB" default:"2000" pp:",omitempty"`
		Worker_FeatureFlushThreshold           string `envconfig:"WORKER_FEATURE_FLUSH_THRESHOLD" default:"512" pp:",omitempty"`
		Worker_ImageURL                        string `envconfig:"WORKER_IMAGE_URL" pp:",omitempty"`
		Worker_MachineType                     string `envconfig:"WORKER_MACHINE_TYPE" default:"e2-standard-4" pp:",omitempty"`
		Worker_MaxConcurrency                  string `envconfig:"WORKER_MAX_CONCURRENCY" default:"4" pp:",omitempty"`
		Worker_PubSubDiagnosticTopic           string `envconfig:"WORKER_PUBSUB_DIAGNOSTIC_TOPIC" default:"flow-diagnostic" pp:",omitempty"`
		Worker_PubSubEdgePassThroughEventTopic string `envconfig:"WORKER_PUBSUB_EDGE_PASS_THROUGH_EVENT_TOPIC" default:"flow-edge-pass-through" pp:",omitempty"`
		Worker_PubSubJobCompleteTopic          string `envconfig:"WORKER_PUBSUB_JOB_COMPLETE_TOPIC" default:"flow-job-complete" pp:",omitempty"`
		Worker_PubSubLogStreamTopic            string `envconfig:"WORKER_PUBSUB_LOG_STREAM_TOPIC" default:"flow-log-stream" pp:",omitempty"`
		Worker_PubSubUserFacingLogTopic        string `envconfig:"WORKER_PUBSUB_USER_FACING_LOG_TOPIC" default:"flow-user-facing-log" pp:",omitempty"`
		Worker_MaxRunDurationSeconds           string `envconfig:"WORKER_MAX_RUN_DURATION_SECONDS" default:"21600" pp:",omitempty"`
		Worker_TaskCount                       string `envconfig:"WORKER_TASK_COUNT" default:"1" pp:",omitempty"`
		Worker_ThreadPoolSize                  string `envconfig:"WORKER_THREAD_POOL_SIZE" default:"30" pp:",omitempty"`
		Worker_RustLog                         string `envconfig:"WORKER_RUST_LOG" default:"info" pp:",omitempty"`
		Worker_DebugServiceURL                 string `envconfig:"WORKER_DEBUG_SERVICE_URL" pp:",omitempty"`

		// websocket
		WebsocketThriftServerURL string `envconfig:"REEARTH_FLOW_WEBSOCKET_SERVER_URL" default:"http://localhost:8000" pp:",omitempty"`
		WebsocketAPISecret       string `envconfig:"REEARTH_FLOW_WEBSOCKET_API_SECRET" pp:",omitempty"`

		// plan policy: "permissive" allows everything; "http" asks the shared
		// Re:Earth policy-check endpoint, which answers from the workspace's plan
		PolicyChecker_Type     string `envconfig:"REEARTH_FLOW_POLICY_CHECKER_TYPE" default:"permissive" pp:",omitempty"`
		PolicyChecker_Endpoint string `envconfig:"REEARTH_FLOW_POLICY_CHECKER_ENDPOINT" pp:",omitempty"`
		PolicyChecker_Token    string `envconfig:"REEARTH_FLOW_POLICY_CHECKER_TOKEN" pp:",omitempty"`
		PolicyChecker_Timeout  int    `envconfig:"REEARTH_FLOW_POLICY_CHECKER_TIMEOUT" default:"30" pp:",omitempty"`

		// internal API for reearth-dashboard: with InternalAPI_Active the server
		// serves only this gRPC API on InternalAPI_Port, and every call must
		// carry InternalAPI_Token
		InternalAPI_Port  string `envconfig:"REEARTH_FLOW_INTERNALAPI_PORT" default:"50051" pp:",omitempty"`
		InternalAPI_Token string `envconfig:"REEARTH_FLOW_INTERNALAPI_TOKEN" pp:",omitempty"`

		// cms
		CMS_Endpoint                          string          `envconfig:"REEARTH_FLOW_GRPC_ENDPOINT_CMS" pp:",omitempty"`
		CMS_Token                             string          `envconfig:"REEARTH_FLOW_GRPC_TOKEN_CMS" pp:",omitempty"`
		CMS_CircuitBreakerDisabled            bool            `envconfig:"REEARTH_FLOW_CMS_CIRCUIT_BREAKER_DISABLED" default:"false" pp:",omitempty"`
		CMS_CircuitBreakerConsecutiveFailures uint32          `envconfig:"REEARTH_FLOW_CMS_CIRCUIT_BREAKER_TRIP" default:"0" pp:",omitempty"`
		CMS_CircuitBreakerTimeout             time.Duration   `envconfig:"REEARTH_FLOW_CMS_CIRCUIT_BREAKER_TIMEOUT" default:"0" pp:",omitempty"`
		CMS_CircuitBreakerInterval            time.Duration   `envconfig:"REEARTH_FLOW_CMS_CIRCUIT_BREAKER_INTERVAL" default:"0" pp:",omitempty"`
		DB_Users                              []appx.NamedURI `pp:",omitempty"`
		Origins                               []string        `pp:",omitempty"`

		// auth
		Auth AuthConfigs `pp:",omitempty"`

		// worker
		Worker_AllowedLocations         []string      `envconfig:"WORKER_BATCH_ALLOWED_LOCATIONS" pp:",omitempty"`
		GraphQL                         GraphQLConfig `pp:",omitempty"`
		TracerSample                    float64       `pp:",omitempty"`
		AssetUploadURLReplacement       bool          `default:"false" pp:",omitempty"`
		Dev                             bool          `pp:",omitempty"`
		HTTPSREDIRECT                   bool          `pp:",omitempty"`
		InternalAPI_Active              bool          `envconfig:"REEARTH_FLOW_INTERNALAPI_ACTIVE" pp:",omitempty"`
		SignupDisabled                  bool          `pp:",omitempty"`
		SkipPermissionCheck             bool          `default:"false"`
		Web_App_Disabled                bool          `pp:",omitempty"`
		Web_Disabled                    bool          `pp:",omitempty"`
		Worker_MaxRetries               string        `envconfig:"WORKER_MAX_RETRIES" default:"3" pp:",omitempty"`
		Worker_CompressIntermediateData bool          `envconfig:"WORKER_COMPRESS_INTERMEDIATE_DATA" default:"false" pp:",omitempty"`
		Worker_EnableDiagnostics        bool          `envconfig:"WORKER_ENABLE_DIAGNOSTICS" default:"false" pp:",omitempty"`
		Worker_FeatureWriterDisable     bool          `envconfig:"WORKER_FEATURE_WRITER_DISABLE" default:"false" pp:",omitempty"`
		Worker_UseSpotVMs               bool          `envconfig:"WORKER_USE_SPOT_VMS" default:"false" pp:",omitempty"`
		CMS_UseTLS                      bool          `envconfig:"REEARTH_FLOW_GRPC_USETLS" default:"true" pp:",omitempty"`

		// health check
		HealthCheck HealthCheckConfig `pp:",omitempty"`
	}

	HealthCheckConfig struct {
		Username string `envconfig:"HEALTH_CHECK_USERNAME" pp:",omitempty"`
		Password string `envconfig:"HEALTH_CHECK_PASSWORD" pp:",omitempty"`
	}
)

func ReadConfig(debug bool) (*Config, error) {
	// load .env
	if err := godotenv.Load(".env"); err != nil && !os.IsNotExist(err) {
		return nil, err
	} else if err == nil {
		log.Infof("config: .env loaded")
	}

	var c Config
	err := envconfig.Process(configPrefix, &c)

	// default values
	if debug {
		c.Dev = true
	}

	c.Host = addHTTPScheme(c.Host)
	if c.Host_Web == "" {
		c.Host_Web = c.Host
	} else {
		c.Host_Web = addHTTPScheme(c.Host_Web)
	}

	if c.AuthSrv.Domain == "" {
		c.AuthSrv.Domain = c.Host
	} else {
		c.AuthSrv.Domain = addHTTPScheme(c.AuthSrv.Domain)
	}

	if c.Host_Web == "" {
		c.Host_Web = c.Host
	}

	if c.AuthSrv.UIDomain == "" {
		c.AuthSrv.UIDomain = c.Host_Web
	} else {
		c.AuthSrv.UIDomain = addHTTPScheme(c.AuthSrv.UIDomain)
	}

	// Derived from Host rather than given a fixed default: a localhost default
	// would hand every deployment that never set it view URLs no browser can
	// open, and nothing would say so.
	if c.ArtifactBaseURL == "" {
		c.ArtifactBaseURL = strings.TrimSuffix(c.Host, "/") + "/artifacts"
	}

	return &c, err
}

func (c *Config) Print() string {
	s := pp.Sprint(c)
	for _, secret := range c.secrets() {
		if secret == "" {
			continue
		}
		s = strings.ReplaceAll(s, secret, "***")
	}
	return s
}

func (c *Config) secrets() []string {
	s := []string{c.DB, c.DB_PG, c.Redis_URL, c.Auth0.ClientSecret, c.HealthCheck.Password, c.SignupSecret, c.WebsocketAPISecret, c.CMS_Token, c.PolicyChecker_Token, c.InternalAPI_Token}
	for _, ac := range c.DB_Users {
		s = append(s, ac.URI)
	}
	return s
}

func (c *Config) HostURL() *url.URL {
	u, err := url.Parse(c.Host)
	if err != nil {
		u = nil
	}
	return u
}

func (c *Config) HostWebURL() *url.URL {
	u, err := url.Parse(c.Host_Web)
	if err != nil {
		u = nil
	}
	return u
}

func (c *Config) AuthConfigs() []AuthProvider {
	return []AuthProvider{c.Auth0, c.Cognito}
}

func (c *Config) Auths() (res AuthConfigs) {
	res = lo.FlatMap(c.AuthConfigs(), func(c AuthProvider, _ int) []AuthConfig { return c.Configs() })
	if c.Auth_ISS != "" {
		var aud []string
		if len(c.Auth_AUD) > 0 {
			aud = append(aud, c.Auth_AUD)
		}
		res = append(res, AuthConfig{
			ISS:      c.Auth_ISS,
			AUD:      aud,
			ALG:      c.Auth_ALG,
			TTL:      c.Auth_TTL,
			ClientID: c.Auth_ClientID,
			JWKSURI:  c.Auth_JWKSURI,
		})
	}
	if ac := c.AuthSrv.AuthConfig(c.Dev, c.Host); ac != nil {
		res = append(res, *ac)
	}
	return append(res, c.Auth...)
}

func (c *Config) JWTProviders() (res []appx.JWTProvider) {
	return c.Auths().JWTProviders()
}

func (c *Config) AuthForWeb() *AuthConfig {
	if ac := c.Auth0.AuthConfigForWeb(); ac != nil {
		return ac
	}
	if c.Auth_ISS != "" {
		var aud []string
		if len(c.Auth_AUD) > 0 {
			aud = append(aud, c.Auth_AUD)
		}
		return &AuthConfig{
			ISS:      c.Auth_ISS,
			AUD:      aud,
			ALG:      c.Auth_ALG,
			TTL:      c.Auth_TTL,
			ClientID: c.Auth_ClientID,
		}
	}
	if ac := c.AuthSrv.AuthConfig(c.Dev, c.Host); ac != nil {
		return ac
	}
	return nil
}

func (c *Config) WebConfig() map[string]any {
	w := make(map[string]any)
	for k, v := range c.Web {
		w[k] = v
	}
	if m, ok := c.Web_Config.Data.(map[string]any); ok {
		for k, v := range m {
			w[k] = v
		}
	}
	return w
}

func addHTTPScheme(host string) string {
	if host == "" {
		return ""
	}
	if !strings.HasPrefix(host, "https://") && !strings.HasPrefix(host, "http://") {
		host = "http://" + host
	}
	return host
}

// Live_Backend values.
const (
	LiveBackendRedis    = "redis"
	LiveBackendPostgres = "postgres"
)
