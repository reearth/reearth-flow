package main

import (
	"context"
	"fmt"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"sync"
	"syscall"
	"time"

	"cloud.google.com/go/pubsub/v2"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/redis/go-redis/v9"

	flow_pubsub "github.com/reearth/reearth-flow/subscriber/internal/adapter/pubsub"
	"github.com/reearth/reearth-flow/subscriber/internal/infrastructure"
	flow_postgres "github.com/reearth/reearth-flow/subscriber/internal/infrastructure/postgres"
	flow_redis "github.com/reearth/reearth-flow/subscriber/internal/infrastructure/redis"
	"github.com/reearth/reearth-flow/subscriber/internal/telemetry"
	"github.com/reearth/reearth-flow/subscriber/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/subscriber/internal/usecase/interactor"
)

func main() {

	ctx, cancel := context.WithCancel(context.Background())
	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, syscall.SIGINT, syscall.SIGTERM)

	conf, cerr := ReadConfig(true)
	if cerr != nil {
		log.Fatalf("failed to load config: %v", cerr)
	}
	log.Printf("config: %s", conf.Print())

	http.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		if _, err := fmt.Fprintf(w, "Subscriber is running"); err != nil {
			log.Printf("failed to write response: %v", err)
		}
	})

	// Health checker will be initialized after clients are created
	var healthChecker *HealthChecker

	listener, err := net.Listen("tcp", ":"+conf.Port)
	if err != nil {
		log.Fatalf("failed to listen on port %s: %v", conf.Port, err)
	}
	log.Printf("[subscriber] HTTP server listening on port %s", conf.Port)

	server := &http.Server{
		Handler: http.DefaultServeMux,
	}

	go func() {
		if err := server.Serve(listener); err != nil && err != http.ErrServerClosed {
			log.Printf("[subscriber] HTTP server error: %v", err)
			cancel()
		}
	}()

	// Initialize OpenTelemetry
	tel, err := telemetry.New(ctx, telemetry.Config{
		Enabled:      conf.TelemetryEnabled,
		TracerType:   conf.TracerType,
		GCPProjectID: conf.GCPProject,
		OTLPEndpoint: conf.OTLPEndpoint,
		Insecure:     conf.OTLPInsecure,
	})
	if err != nil {
		log.Fatalf("failed to initialize telemetry: %v", err)
	}
	defer func() {
		shutdownCtx, shutdownCancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer shutdownCancel()
		if err := tel.Shutdown(shutdownCtx); err != nil {
			log.Printf("failed to shutdown telemetry: %v", err)
		}
	}()
	if conf.TelemetryEnabled {
		tracerType := conf.TracerType
		if tracerType == "" {
			if conf.GCPProject != "" {
				tracerType = "gcp (auto)"
			} else {
				tracerType = "otlp (auto)"
			}
		}
		log.Printf("[subscriber] OpenTelemetry enabled, tracer type: %s", tracerType)
	} else {
		log.Println("[subscriber] OpenTelemetry disabled")
	}

	// Initialize PubSub client
	pubsubClient, err := pubsub.NewClient(ctx, conf.GCPProject)
	if err != nil {
		log.Fatalf("Failed to create pubsub client: %v", err)
	}
	defer func() {
		if cerr := pubsubClient.Close(); cerr != nil {
			log.Printf("failed to close pubsub client: %v", cerr)
		}
	}()

	// Initialize the live store: Redis by default, or Postgres for
	// environments that run without Redis.
	var (
		redisClient  *redis.Client
		postgresPing func(context.Context) error
		liveStore    infrastructure.LiveStore
		pgPool       *pgxpool.Pool
	)
	// The live store and the diagnostic store share one pool when both are on Postgres.
	postgresPool := func() *pgxpool.Pool {
		if pgPool == nil {
			p, err := pgxpool.New(ctx, conf.DBPG)
			if err != nil {
				log.Fatalf("Failed to create Postgres pool: %v", err)
			}
			pgPool = p
		}
		return pgPool
	}
	defer func() {
		if pgPool != nil {
			pgPool.Close()
		}
	}()
	switch conf.LiveBackend {
	case LiveBackendPostgres:
		pool := postgresPool()

		pgStorage := flow_postgres.NewStorage(pool)
		// Don't consume events until the live tables exist and are writable.
		readyCtx, readyCancel := context.WithTimeout(ctx, 10*time.Second)
		err = pgStorage.Ping(readyCtx)
		readyCancel()
		if err != nil {
			log.Fatalf("Postgres live store not ready: %v", err)
		}
		postgresPing = pgStorage.Ping
		liveStore = pgStorage
		go flow_postgres.NewJanitor(pool).Run(ctx)
		log.Println("[subscriber] Live backend: postgres")
	default:
		opt, err := redis.ParseURL(conf.RedisURL)
		if err != nil {
			log.Fatalf("Failed to parse Redis URL: %v", err)
		}
		redisClient = redis.NewClient(opt)
		if err := redisClient.Ping(ctx).Err(); err != nil {
			log.Fatalf("Failed to connect to Redis: %v", err)
		}
		defer func() {
			if rerr := redisClient.Close(); rerr != nil {
				log.Printf("failed to close redis client: %v", rerr)
			}
		}()
		liveStore = infrastructure.NewRedisLiveStore(flow_redis.NewRedisStorage(redisClient))
		log.Println("[subscriber] Live backend: redis")
	}

	// Initialize storage components
	logStorage := infrastructure.NewLogStorageImpl(liveStore)
	userFacingLogStorage := infrastructure.NewUserFacingLogStorageImpl(liveStore)

	var diagnosticStorage gateway.DiagnosticStorage
	var diagnosticsPing func(context.Context) error
	if conf.DiagnosticSubscriptionID != "" {
		nodeDiagnostics := flow_postgres.NewNodeDiagnostics(postgresPool())
		// Don't consume diagnostics until node_diagnostics exists and is writable.
		readyCtx, readyCancel := context.WithTimeout(ctx, 10*time.Second)
		err = nodeDiagnostics.Ping(readyCtx)
		readyCancel()
		if err != nil {
			log.Fatalf("Postgres diagnostic store not ready: %v", err)
		}
		diagnosticsPing = nodeDiagnostics.Ping
		diagnosticStorage = infrastructure.NewDiagnosticStorageImpl(liveStore, nodeDiagnostics)
	}

	// Built after the stores so it can check each one in use.
	healthChecker = NewHealthChecker(conf, "dev", redisClient, pubsubClient, postgresPing, diagnosticsPing)
	http.HandleFunc("/health", healthChecker.Handler())

	// Set up subscribers with respective subscriptions
	var wg sync.WaitGroup

	// Set up log subscriber if configured
	if conf.LogSubscriptionID != "" {
		logSub := pubsubClient.Subscriber(conf.LogSubscriptionID)
		logSubAdapter := flow_pubsub.NewRealSubscription(logSub)
		logSubscriberUC := interactor.NewLogSubscriberUseCase(logStorage)
		logSubscriber := flow_pubsub.NewLogSubscriber(logSubAdapter, logSubscriberUC)

		wg.Add(1)
		go func() {
			defer wg.Done()
			log.Println("[subscriber] Starting log subscriber...")
			if err := logSubscriber.StartListening(ctx); err != nil {
				log.Printf("[subscriber] Log subscriber error: %v", err)
				cancel()
			}
			log.Println("[subscriber] Log subscriber stopped")
		}()
	} else {
		log.Println("Log subscription ID not provided, log subscriber will not be started")
	}

	if conf.DiagnosticSubscriptionID != "" && diagnosticStorage != nil {
		diagnosticSub := pubsubClient.Subscriber(conf.DiagnosticSubscriptionID)
		diagnosticSubAdapter := flow_pubsub.NewRealSubscription(diagnosticSub)
		diagnosticSubscriberUC := interactor.NewDiagnosticSubscriberUseCase(diagnosticStorage)
		diagnosticSubscriber := flow_pubsub.NewDiagnosticSubscriber(diagnosticSubAdapter, diagnosticSubscriberUC)

		wg.Add(1)
		go func() {
			defer wg.Done()
			log.Println("[subscriber] Starting diagnostic subscriber...")
			if err := diagnosticSubscriber.StartListening(ctx); err != nil {
				log.Printf("[subscriber] Diagnostic subscriber error: %v", err)
				cancel()
			}
			log.Println("[subscriber] Diagnostic subscriber stopped")
		}()
	} else if conf.DiagnosticSubscriptionID != "" {
		log.Println("Diagnostic storage not properly initialized, diagnostic subscriber will not be started")
	} else {
		log.Println("Diagnostic subscription ID not provided, diagnostic subscriber will not be started")
	}

	// Set up user-facing log subscriber if configured
	if conf.UserFacingLogSubscriptionID != "" {
		userFacingLogSub := pubsubClient.Subscriber(conf.UserFacingLogSubscriptionID)
		userFacingLogSubAdapter := flow_pubsub.NewRealSubscription(userFacingLogSub)
		userFacingLogSubscriberUC := interactor.NewUserFacingLogSubscriberUseCase(userFacingLogStorage)
		userFacingLogSubscriber := flow_pubsub.NewUserFacingLogSubscriber(userFacingLogSubAdapter, userFacingLogSubscriberUC)

		wg.Add(1)
		go func() {
			defer wg.Done()
			log.Println("[subscriber] Starting user facing log subscriber...")
			if err := userFacingLogSubscriber.StartListening(ctx); err != nil {
				log.Printf("[subscriber] User facing log subscriber error: %v", err)
				cancel()
			}
			log.Println("[subscriber] User facing log subscriber stopped")
		}()
	} else {
		log.Println("User facing log subscription ID not provided, user facing log subscriber will not be started")
	}

	if conf.JobCompleteSubscriptionID != "" {
		jobStorage := infrastructure.NewJobStorageImpl(liveStore)
		jobSub := pubsubClient.Subscriber(conf.JobCompleteSubscriptionID)
		jobSubAdapter := flow_pubsub.NewRealSubscription(jobSub)
		jobSubscriberUC := interactor.NewJobSubscriberUseCase(jobStorage)
		jobSubscriber := flow_pubsub.NewJobSubscriber(jobSubAdapter, jobSubscriberUC)

		wg.Add(1)
		go func() {
			defer wg.Done()
			log.Println("[subscriber] Starting job complete subscriber...")
			if err := jobSubscriber.StartListening(ctx); err != nil {
				log.Printf("[subscriber] Job complete subscriber error: %v", err)
				cancel()
			}
			log.Println("[subscriber] Job complete subscriber stopped")
		}()
	} else {
		log.Println("Job complete subscription ID not provided, job subscriber will not be started")
	}

	// Set up graceful shutdown handler
	go func() {
		sig := <-sigCh
		log.Printf("[subscriber] Received signal: %v. Shutting down...", sig)
		shutdownCtx, shutdownCancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer shutdownCancel()
		if err := server.Shutdown(shutdownCtx); err != nil {
			log.Printf("[subscriber] HTTP server shutdown error: %v", err)
		}
		cancel()
	}()

	wg.Wait()
	log.Println("[subscriber] All subscribers stopped gracefully.")
}
