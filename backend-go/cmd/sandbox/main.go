// Command sandbox serves the sandbox Connect API. It checks SSO access tokens with keys it reads itself.
package main

import (
	"context"
	"fmt"
	"log/slog"
	"os"
	"os/signal"
	"syscall"

	"dim/app-sandbox-backend/internal/app"
	"dim/app-sandbox-backend/internal/config"
)

func main() {
	slog.SetDefault(newLogger(os.Getenv("LOG_FORMAT")))
	if err := serve(); err != nil {
		slog.Error("sandbox", "err", err)
		os.Exit(1)
	}
}

// serve reads the config, builds the app and runs it until the process is asked to stop. It returns instead of
// exiting, so the deferred closes run.
func serve() error {
	cfg, err := config.Load()
	if err != nil {
		return fmt.Errorf("config: %w", err)
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	application, err := app.Build(ctx, cfg)
	if err != nil {
		return err
	}
	defer application.Close()
	return application.Run(ctx)
}

func newLogger(format string) *slog.Logger {
	if format == "json" {
		return slog.New(slog.NewJSONHandler(os.Stderr, nil))
	}
	return slog.New(slog.NewTextHandler(os.Stderr, nil))
}
