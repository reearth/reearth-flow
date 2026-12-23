package app

import (
	"context"
	"strconv"
	"time"

	"github.com/exaring/otelpgx"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/redis/go-redis/extra/redisotel/v9"
	"github.com/redis/go-redis/v9"
	"github.com/reearth/reearth-flow/api/internal/app/config"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/auth0"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/cloudrunworker"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/cms"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/fs"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/gcpbatch"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/gcpscheduler"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/gcs"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/policy"
	postgresrepo "github.com/reearth/reearth-flow/api/internal/infrastructure/postgres"
	redisrepo "github.com/reearth/reearth-flow/api/internal/infrastructure/redis"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/circuitbreaker"
	"github.com/reearth/reearthx/account/accountinfrastructure/accountmongo"
	"github.com/reearth/reearthx/account/accountusecase/accountgateway"
	"github.com/reearth/reearthx/account/accountusecase/accountrepo"
	"github.com/reearth/reearthx/log"
	"github.com/reearth/reearthx/mongox"
	"github.com/spf13/afero"
	"go.mongodb.org/mongo-driver/mongo"
	"go.mongodb.org/mongo-driver/mongo/options"
	"go.opentelemetry.io/contrib/instrumentation/go.mongodb.org/mongo-driver/mongo/otelmongo"
)

const accountDatabaseName = "reearth-account"

func initReposAndGateways(ctx context.Context, conf *config.Config, _ bool) (*repo.Container, *gateway.Container, *accountrepo.Container, *accountgateway.Container) {
	gateways := &gateway.Container{}
	acGateways := &accountgateway.Container{}

	// Mongo holds only the accounts database; Flow's own data is in Postgres.
	client, err := mongo.Connect(
		ctx,
		options.Client().
			ApplyURI(conf.DB).
			SetMonitor(otelmongo.NewMonitor()),
	)
	if err != nil {
		log.Fatalf("mongo error: %+v\n", err)
	}

	accountDatabase := conf.DB_Account
	accountRepoCompat := false
	if accountDatabase == "" {
		accountDatabase = accountDatabaseName
		accountRepoCompat = true
	}

	accountUsers := make([]accountrepo.User, 0, len(conf.DB_Users))
	for _, u := range conf.DB_Users {
		c, err := mongo.Connect(ctx, options.Client().ApplyURI(u.URI).SetMonitor(otelmongo.NewMonitor()))
		if err != nil {
			log.Fatalf("mongo error: %+v\n", err)
		}
		accountUsers = append(accountUsers, accountmongo.NewUserWithHost(mongox.NewClient(accountDatabase, c), u.Name))
	}

	txAvailable := mongox.IsTransactionAvailable(conf.DB)

	accountRepos, err := accountmongo.New(ctx, client, accountDatabase, txAvailable, accountRepoCompat, accountUsers)
	if err != nil {
		log.Fatalf("Failed to init mongo: %+v\n", err)
	}

	if conf.DB_PG == "" {
		log.Fatalf("REEARTH_FLOW_DB_PG is required")
	}
	// Shared with the live store when it also uses Postgres.
	pgPool := newPGPool(ctx, conf.DB_PG)
	repos, err := postgresrepo.New(ctx, pgPool, accountRepos)
	if err != nil {
		log.Fatalf("Failed to init postgres: %+v\n", err)
	}
	// Live job data (logs, diagnostics, job-complete events) and the usage counter
	gateways.LiveStore, gateways.UsageCounter = initLiveStore(ctx, conf, pgPool)

	// File
	gateways.File = initFile(ctx, conf)

	// Batch
	gateways.Batch, gateways.JobLifetime = initBatch(ctx, conf)

	// CloudRunWorker (must be after File)
	gateways.CloudRunWorker = initCloudRunWorker(ctx, conf, gateways.File)

	// Scheduler
	gateways.Scheduler = initScheduler(ctx, conf)

	// Auth0
	auth0 := auth0.New(conf.Auth0.Domain, conf.Auth0.ClientID, conf.Auth0.ClientSecret)
	acGateways.Authenticator = auth0

	// CMS
	gateways.CMS = initCMS(ctx, conf)

	// Plan policy
	gateways.PolicyChecker = initPolicyChecker(ctx, conf)

	return repos, gateways, accountRepos, acGateways
}

func initFile(ctx context.Context, conf *config.Config) (fileRepo gateway.File) {
	var err error
	if conf.GCS.IsConfigured() {
		log.Infofc(ctx, "file: GCS storage is used: %s\n", conf.GCS.BucketName)
		fileRepo, err = gcs.NewFile(conf.GCS.BucketName, conf.AssetBaseURL, conf.ArtifactBaseURL, conf.GCS.PublicationCacheControl, conf.AssetUploadURLReplacement)
		if err != nil {
			log.Fatalf("file: failed to init GCS storage: %s\n", err.Error())
		}
		return
	}

	log.Infof("file: local storage is used")
	afs := afero.NewBasePathFs(afero.NewOsFs(), "data")
	fileRepo, err = fs.NewFile(afs, conf.AssetBaseURL, conf.WorkflowBaseURL)
	if err != nil {
		log.Fatalf("file: init error: %+v", err)
	}
	return fileRepo
}

// initBatch also returns how long Batch can keep a job alive, which bounds how
// long a pending or running job counts toward the plan's concurrent jobs.
// Without Batch it is 0, which uses the default.
func initBatch(ctx context.Context, conf *config.Config) (gateway.Batch, time.Duration) {
	if conf.Worker_ImageURL == "" {
		return nil, 0
	}

	if conf.GCPProject == "" {
		log.Fatal("GCP project ID is required")
	}
	if conf.GCPRegion == "" {
		log.Fatal("GCP region is required")
	}

	bootDiskSize, err := strconv.Atoi(conf.Worker_BootDiskSizeGB)
	if err != nil {
		log.Fatalf("invalid boot disk size: %v", err)
	}

	computeCpuMilli, err := strconv.Atoi(conf.Worker_ComputeCpuMilli)
	if err != nil {
		log.Fatalf("invalid boot disk size: %v", err)
	}

	computeMemoryMib, err := strconv.Atoi(conf.Worker_ComputeMemoryMib)
	if err != nil {
		log.Fatalf("invalid task count: %v", err)
	}

	taskCount, err := strconv.Atoi(conf.Worker_TaskCount)
	if err != nil {
		log.Fatalf("invalid task count: %v", err)
	}

	maxRunDurationSeconds, err := strconv.Atoi(conf.Worker_MaxRunDurationSeconds)
	if err != nil {
		log.Fatalf("invalid max run duration seconds: %v", err)
	}

	maxRetryCount, err := strconv.Atoi(conf.Worker_MaxRetries)
	if err != nil {
		log.Fatalf("invalid max retries: %v", err)
	}
	if maxRetryCount < 0 {
		log.Fatalf("invalid max retries: must be non-negative, got %d", maxRetryCount)
	}

	config := gcpbatch.BatchConfig{
		AllowedLocations:                conf.Worker_AllowedLocations,
		BinaryPath:                      conf.Worker_BinaryPath,
		BootDiskSizeGB:                  bootDiskSize,
		BootDiskType:                    conf.Worker_BootDiskType,
		ChannelBufferSize:               conf.Worker_ChannelBufferSize,
		ComputeCpuMilli:                 computeCpuMilli,
		ComputeMemoryMib:                computeMemoryMib,
		FeatureFlushThreshold:           conf.Worker_FeatureFlushThreshold,
		ImageURI:                        conf.Worker_ImageURL,
		MachineType:                     conf.Worker_MachineType,
		PubSubDiagnosticTopic:           conf.Worker_PubSubDiagnosticTopic,
		PubSubEdgePassThroughEventTopic: conf.Worker_PubSubEdgePassThroughEventTopic,
		PubSubLogStreamTopic:            conf.Worker_PubSubLogStreamTopic,
		PubSubJobCompleteTopic:          conf.Worker_PubSubJobCompleteTopic,
		PubSubUserFacingLogTopic:        conf.Worker_PubSubUserFacingLogTopic,
		ProjectID:                       conf.GCPProject,
		Region:                          conf.GCPRegion,
		RustLog:                         conf.Worker_RustLog,
		SAEmail:                         conf.Worker_BatchSAEmail,
		MaxRetryCount:                   maxRetryCount,
		MaxRunDurationSeconds:           maxRunDurationSeconds,
		TaskCount:                       taskCount,
		ThreadPoolSize:                  conf.Worker_ThreadPoolSize,
		CompressIntermediateData:        conf.Worker_CompressIntermediateData,
		EnableDiagnostics:               conf.Worker_EnableDiagnostics,
		FeatureWriterDisable:            conf.Worker_FeatureWriterDisable,
		UseSpotVMs:                      conf.Worker_UseSpotVMs,
	}

	batchRepo, err := gcpbatch.NewBatch(ctx, config)
	if err != nil {
		log.Fatalf("failed to create Batch repository: %v", err)
	}

	return batchRepo, config.JobLifetime()
}

func initCloudRunWorker(ctx context.Context, conf *config.Config, fileRepo gateway.File) gateway.CloudRunWorker {
	if conf.Worker_DebugServiceURL == "" || fileRepo == nil {
		return nil
	}
	w, err := cloudrunworker.New(ctx, conf.Worker_DebugServiceURL, fileRepo)
	if err != nil {
		log.Fatalf("failed to create CloudRunWorker: %v", err)
	}
	return w
}

func newPGPool(ctx context.Context, dsn string) *pgxpool.Pool {
	pgxCfg, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		log.Fatalf("postgres error: %+v\n", err)
	}
	pgxCfg.ConnConfig.Tracer = otelpgx.NewTracer()
	pool, err := pgxpool.NewWithConfig(ctx, pgxCfg)
	if err != nil {
		log.Fatalf("postgres error: %+v\n", err)
	}
	return pool
}

// initLiveStore picks the job live-data store per Live_Backend.
// The usage counter always uses Redis and is disabled without it.
func initLiveStore(ctx context.Context, conf *config.Config, pgPool *pgxpool.Pool) (gateway.LiveStore, gateway.UsageCounter) {
	var client *redis.Client
	var usageCounter gateway.UsageCounter
	if conf.Redis_URL == "" {
		log.Infofc(ctx, "plan limits: Redis is not configured, so API trigger calls per day are not limited")
	} else {
		opt, err := redis.ParseURL(conf.Redis_URL)
		if err != nil {
			log.Fatalf("failed to parse redis url: %s\n", err.Error())
		}
		client = redis.NewClient(opt)
		if err := redisotel.InstrumentTracing(client); err != nil {
			log.Warnf("failed to instrument redis tracing: %s\n", err.Error())
		}
		usageCounter = redisrepo.NewUsageCounter(client)
	}

	switch conf.Live_Backend {
	case "", config.LiveBackendRedis:
		if client == nil {
			return nil, nil
		}
		log.Infofc(ctx, "log: redis storage is used: %s\n", conf.Redis_URL)
		store, err := redisrepo.NewRedisLog(client)
		if err != nil {
			log.Warnf("log: failed to init redis storage: %s\n", err.Error())
		}
		return store, usageCounter
	case config.LiveBackendPostgres:
		log.Infofc(ctx, "log: postgres storage is used")
		return postgresrepo.NewLiveStore(pgPool), usageCounter
	default:
		log.Fatalf("unknown REEARTH_FLOW_LIVE_BACKEND %q (want redis or postgres)", conf.Live_Backend)
		return nil, nil
	}
}

func initScheduler(ctx context.Context, conf *config.Config) gateway.Scheduler {
	if conf.GCPProject == "" || conf.GCPRegion == "" {
		log.Info("Scheduler disabled: GCP project or region not configured")
		return nil
	}

	if conf.Scheduler_SAEmail == "" {
		log.Warnf("Scheduler: REEARTH_FLOW_SCHEDULER_SA_EMAIL is not set; scheduled runs will be refused")
	}

	config := gcpscheduler.SchedulerConfig{
		ProjectID:           conf.GCPProject,
		Location:            conf.GCPRegion,
		Host:                conf.Host,
		ServiceAccountEmail: conf.Scheduler_SAEmail,
	}

	scheduler, err := gcpscheduler.NewScheduler(ctx, config)
	if err != nil {
		log.Errorf("failed to create Scheduler: %v", err)
		return nil
	}

	log.Infofc(ctx, "Scheduler enabled for project %s in region %s targeting %s", conf.GCPProject, conf.GCPRegion, conf.Host)
	return scheduler
}

func initPolicyChecker(ctx context.Context, conf *config.Config) gateway.PolicyChecker {
	switch conf.PolicyChecker_Type {
	case "http":
		if conf.PolicyChecker_Endpoint == "" {
			log.Fatalf("policy checker: REEARTH_FLOW_POLICY_CHECKER_ENDPOINT is required for the http checker")
		}
		log.Infofc(ctx, "policy checker: http, endpoint=%s", conf.PolicyChecker_Endpoint)
		return policy.NewHTTP(conf.PolicyChecker_Endpoint, conf.PolicyChecker_Token, time.Duration(conf.PolicyChecker_Timeout)*time.Second)
	case "", "permissive":
		// No checker rather than one that allows everything, so callers skip
		// the counting a plan limit needs.
		log.Infofc(ctx, "policy checker: none, every plan constraint is allowed")
		return nil
	default:
		log.Fatalf("policy checker: unknown type %q (want permissive or http)", conf.PolicyChecker_Type)
		return nil
	}
}

func initCMS(ctx context.Context, conf *config.Config) gateway.CMS {
	if conf.CMS_Endpoint == "" {
		log.Info("CMS disabled: endpoint not configured")
		return nil
	}

	if conf.CMS_Token == "" {
		log.Warn("CMS: no authentication token provided")
	}

	cmsClient, err := cms.NewGRPCClient(conf.CMS_Endpoint, conf.CMS_Token, conf.CMS_UseTLS)
	if err != nil {
		log.Errorf("failed to create CMS client: %v", err)
		return nil
	}

	if conf.CMS_CircuitBreakerDisabled {
		log.Infofc(ctx, "CMS enabled: endpoint=%s (circuit breaker disabled)", conf.CMS_Endpoint)
		return cmsClient
	}

	cbCfg := circuitbreaker.DefaultConfig("cms")
	if conf.CMS_CircuitBreakerConsecutiveFailures > 0 {
		cbCfg.ConsecutiveFailures = conf.CMS_CircuitBreakerConsecutiveFailures
	}
	if conf.CMS_CircuitBreakerTimeout > 0 {
		cbCfg.Timeout = conf.CMS_CircuitBreakerTimeout
	}
	if conf.CMS_CircuitBreakerInterval > 0 {
		cbCfg.Interval = conf.CMS_CircuitBreakerInterval
	}

	log.Infofc(ctx,
		"CMS enabled: endpoint=%s (circuit breaker: trip=%d, timeout=%s, interval=%s)",
		conf.CMS_Endpoint, cbCfg.ConsecutiveFailures, cbCfg.Timeout, cbCfg.Interval,
	)
	return cms.NewCircuitBreakerCMS(cmsClient, cbCfg)
}
