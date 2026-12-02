package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"time"

	"cloud.google.com/go/pubsub/v2"
	"github.com/hellofresh/health-go/v5"
	healthRedis "github.com/hellofresh/health-go/v5/checks/redis"
	"github.com/redis/go-redis/v9"
)

type HealthChecker struct {
	health *health.Health
	config *Config
}

func NewHealthChecker(
	conf *Config,
	ver string,
	redisClient *redis.Client,
	pubsubClient *pubsub.Client,
	postgresPing func(context.Context) error,
	diagnosticsPing func(context.Context) error,
) *HealthChecker {
	checks := []health.Config{}

	if redisClient != nil && conf.RedisURL != "" {
		checks = append(checks, health.Config{
			Name:      "redis",
			Timeout:   time.Second * 5,
			SkipOnErr: false,
			Check:     healthRedis.New(healthRedis.Config{DSN: conf.RedisURL}),
		})
	}

	// The live store when LiveBackend is postgres; nil otherwise.
	if postgresPing != nil {
		checks = append(checks, health.Config{
			Name:      "postgres",
			Timeout:   time.Second * 5,
			SkipOnErr: false,
			Check:     postgresPing,
		})
	}

	// The durable diagnostic store when the diagnostic subscription is set; nil otherwise.
	// Reported but not fatal: diagnostic writes are best-effort, so a probe must not restart the subscriber over them.
	if diagnosticsPing != nil {
		checks = append(checks, health.Config{
			Name:      "node-diagnostics",
			Timeout:   time.Second * 5,
			SkipOnErr: true,
			Check:     nodeDiagnosticsCheck(diagnosticsPing),
		})
	}

	if pubsubClient != nil && conf.GCPProject != "" {
		checks = append(checks, health.Config{
			Name:      "pubsub",
			Timeout:   time.Second * 10,
			SkipOnErr: false,
			Check:     createPubSubCheck(pubsubClient, conf),
		})
	}

	h, err := health.New(health.WithComponent(health.Component{
		Name:    "reearth-flow-subscriber",
		Version: ver,
	}), health.WithChecks(checks...))
	if err != nil {
		h, _ = health.New(health.WithComponent(health.Component{
			Name:    "reearth-flow-subscriber",
			Version: ver,
		}))
	}

	return &HealthChecker{
		health: h,
		config: conf,
	}
}

func (hc *HealthChecker) Handler() http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if hc.config.HealthCheckUsername != "" && hc.config.HealthCheckPassword != "" {
			username, password, ok := r.BasicAuth()
			if !ok || username != hc.config.HealthCheckUsername || password != hc.config.HealthCheckPassword {
				w.Header().Set("Content-Type", "application/json")
				w.WriteHeader(http.StatusUnauthorized)
				_ = json.NewEncoder(w).Encode(map[string]string{
					"error": "unauthorized",
				})
				return
			}
		}

		hc.health.Handler().ServeHTTP(w, r)
	}
}

func (hc *HealthChecker) Check(ctx context.Context) error {
	result := hc.health.Measure(ctx)
	if len(result.Failures) > 0 {
		return &HealthCheckError{Failures: result.Failures}
	}
	return nil
}

type HealthCheckError struct {
	Failures map[string]string
}

func (e *HealthCheckError) Error() string {
	return "health check failed"
}

// errNodeDiagnosticsUnavailable is all /health shows, so table and privilege details stay in the logs.
var errNodeDiagnosticsUnavailable = errors.New("node diagnostics store unavailable")

func nodeDiagnosticsCheck(ping func(context.Context) error) func(context.Context) error {
	return func(ctx context.Context) error {
		if err := ping(ctx); err != nil {
			log.Printf("[subscriber] node-diagnostics health check failed: %v", err)
			return errNodeDiagnosticsUnavailable
		}
		return nil
	}
}

func createPubSubCheck(client *pubsub.Client, conf *Config) func(ctx context.Context) error {
	return func(ctx context.Context) error {
		subscriptions := []string{
			conf.LogSubscriptionID,
			conf.UserFacingLogSubscriptionID,
			conf.JobCompleteSubscriptionID,
		}

		for _, subID := range subscriptions {
			if subID != "" {
				sub := client.Subscriber(subID)
				if sub.ID() == "" {
					return fmt.Errorf("invalid subscription: %s", subID)
				}
				return nil
			}
		}

		return fmt.Errorf("no subscriptions configured")
	}
}
