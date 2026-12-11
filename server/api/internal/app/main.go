package app

import (
	"context"
	"fmt"
	"net"
	"net/http"
	"net/url"
	"os"
	"os/signal"
	"strings"
	"time"

	"github.com/labstack/echo/v4"
	"github.com/reearth/reearth-accounts/server/pkg/gqlclient"
	"github.com/reearth/reearth-flow/api/internal/app/config"
	authserver "github.com/reearth/reearth-flow/api/internal/infrastructure/auth"
	"github.com/reearth/reearth-flow/api/internal/infrastructure/permission"
	"github.com/reearth/reearth-flow/api/internal/rbac"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interactor"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearthx/account/accountusecase/accountgateway"
	"github.com/reearth/reearthx/account/accountusecase/accountrepo"
	"github.com/reearth/reearthx/log"
	"go.opentelemetry.io/contrib/instrumentation/net/http/otelhttp"
	"golang.org/x/net/http2"
	"golang.org/x/net/http2/h2c"
	"google.golang.org/api/idtoken"
)

func Start(debug bool, version string) {
	log.Infof("reerath-flow %s", version)

	ctx := context.Background()

	conf, cerr := config.ReadConfig(debug)
	if cerr != nil {
		log.Fatalf("failed to load config: %v", cerr)
	}
	log.Infof("config: %s", conf.Print())

	initProfiler(conf.Profiler, version)

	tracerProvider := initTracer(ctx, conf)
	defer func() {
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		if err := tracerProvider.Shutdown(shutdownCtx); err != nil {
			log.Errorf("Failed to shut down tracer: %s\n", err.Error())
		}
	}()

	repos, gateways, acRepos, acGateways := initReposAndGateways(ctx, conf, debug)

	if conf.InternalAPI_Active {
		startInternalAPI(&ServerConfig{
			Config:          conf,
			Debug:           debug,
			Repos:           repos,
			AccountRepos:    acRepos,
			Gateways:        gateways,
			AccountGateways: acGateways,
		})
		return
	}

	go reconcileScheduledJobs(repos, gateways)

	// Health checker
	healthChecker := NewHealthChecker(conf, version, gateways.File, gateways.LiveStore)

	if conf.AccountsApiHost == "" {
		log.Error("accounts host configuration is required")
		return
	}
	if _, err := url.Parse(conf.AccountsApiHost); err != nil {
		log.Errorf("invalid accounts host URL: %v", err)
		return
	}

	// AccountGQLClient
	const accountsTimeoutSec = 30
	accountGQLClient := gqlclient.NewClient(conf.AccountsApiHost, accountsTimeoutSec, otelhttp.NewTransport(authserver.NewDynamicAuthTransport()))

	// PermissionChecker
	permissionChecker := permission.NewChecker(accountGQLClient.CerbosRepo, accountGQLClient.WorkspaceRepo, rbac.ServiceName)

	serverCfg := &ServerConfig{
		Config:            conf,
		Debug:             debug,
		Repos:             repos,
		AccountRepos:      acRepos,
		Gateways:          gateways,
		AccountGateways:   acGateways,
		PermissionChecker: permissionChecker,
		AccountGQLClient:  accountGQLClient,
		HealthChecker:     healthChecker,
	}

	httpServer := NewServer(ctx, serverCfg)
	authService := authserver.NewServer(conf.JWTProviders(), &authserver.ProjectDocumentAccess{
		Projects:            repos.Project,
		Access:              repos.ProjectAccess,
		Users:               accountGQLClient.UserRepo,
		Checker:             permissionChecker,
		SkipPermissionCheck: conf.SkipPermissionCheck,
	}, authserver.NewVersionHandler(conf.WebsocketAPISecret, repos.Project))
	if conf.WebsocketAPISecret == "" {
		log.Warn("REEARTH_FLOW_WEBSOCKET_API_SECRET is not set: saved workflow versions will not update projects")
	}

	mainHandler := http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if strings.HasPrefix(r.URL.Path, "/auth") {
			authService.ServeHTTP(w, r)
			return
		}
		httpServer.ServeHTTP(w, r)
	})

	log.Infof("Starting server on %s", httpServer.address)

	h2s := &http2.Server{}
	handler := h2c.NewHandler(mainHandler, h2s)

	server := &http.Server{
		Addr:    httpServer.address,
		Handler: handler,
	}

	go func() {
		if err := server.ListenAndServe(); err != nil && err != http.ErrServerClosed {
			log.Fatalf("failed to run server: %v", err)
		}
	}()

	quit := make(chan os.Signal, 1)
	signal.Notify(quit, os.Interrupt)
	<-quit

	log.Info("Shutting down server...")
	if err := server.Shutdown(ctx); err != nil {
		log.Errorf("Server forced to shutdown: %v", err)
	}
}

// reconcileScheduledJobs fixes the scheduler's trigger jobs once per start (see
// interactor.ReconcileScheduledJobs). It runs in the background so a slow or
// failing scheduler does not hold up serving.
func reconcileScheduledJobs(repos *repo.Container, gateways *gateway.Container) {
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Minute)
	defer cancel()
	if err := interactor.ReconcileScheduledJobs(ctx, repos.Trigger, gateways.Scheduler); err != nil {
		log.Errorf("[Scheduler] reconciling scheduled jobs: %v", err)
	}
}

type WebServer struct {
	appServer *echo.Echo
	address   string
}

type ServerConfig struct {
	PermissionChecker gateway.PermissionChecker
	Config            *config.Config
	Repos             *repo.Container
	AccountRepos      *accountrepo.Container // TODO: Remove this field once the migration is complete.
	Gateways          *gateway.Container
	AccountGateways   *accountgateway.Container // TODO: Remove this field once the migration is complete.
	AccountGQLClient  *gqlclient.Client
	HealthChecker     *HealthChecker
	// IDTokenValidator checks the Google-signed ID tokens of Cloud Scheduler and Pub/Sub push calls; nil means idtoken.Validate.
	IDTokenValidator func(ctx context.Context, token, audience string) (*idtoken.Payload, error)
	Debug            bool
}

func NewServer(ctx context.Context, cfg *ServerConfig) *WebServer {
	port := cfg.Config.Port
	if port == "" {
		port = "8080"
	}

	host := cfg.Config.ServerHost
	if host == "" {
		if cfg.Debug {
			host = "localhost"
		} else {
			host = "0.0.0.0"
		}
	}
	address := fmt.Sprintf("%s:%s", host, port)

	e := initEcho(ctx, cfg)

	return &WebServer{
		address:   address,
		appServer: e,
	}
}

func (w *WebServer) ServeHTTP(wr http.ResponseWriter, r *http.Request) {
	w.appServer.ServeHTTP(wr, r)
}

func (w *WebServer) Serve(l net.Listener) error {
	return w.appServer.Server.Serve(l)
}

func (w *WebServer) Shutdown(ctx context.Context) error {
	return w.appServer.Shutdown(ctx)
}
