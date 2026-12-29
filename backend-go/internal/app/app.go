// Package app wires the sandbox: it builds the modules and both transports from a config, serves them, and closes
// what it opened. The composition root (cmd/sandbox) only calls Build, Run and Close.
package app

import (
	"context"
	"crypto/tls"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"net/url"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	fastadapter "dim/app-sandbox-backend/internal/adapters/fast"
	"dim/app-sandbox-backend/internal/adapters/peer"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/api"
	"dim/app-sandbox-backend/internal/config"
	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/modules/draw"
	"dim/app-sandbox-backend/internal/modules/hello"
	"dim/app-sandbox-backend/internal/modules/notify"
	"dim/app-sandbox-backend/internal/modules/relay"
	"dim/app-sandbox-backend/internal/modules/room"
	"dim/app-sandbox-backend/internal/modules/wscommon"
	"dim/app-sandbox-backend/internal/platform/db"
	"dim/app-sandbox-backend/internal/platform/delegation"
	"dim/app-sandbox-backend/internal/server"
	"dim/auth"
	"dim/fast"
	"dim/fast/devcert"
	"dim/ws"
	"dim/ws/ticket"
)

// appID names this app in ws-common channels. It equals the SSO client_id of the browser tokens.
const appID = "app-sandbox"

// App is a built sandbox: its modules, its transports and the resources they hold.
type App struct {
	cfg   config.Config
	pool  *pgxpool.Pool
	fast  *fast.Server
	http  *http.Server
	wtTLS *tls.Config
}

// Build opens the database, wires the modules and prepares both transports. Nothing listens until Run.
// On error Build releases what it already opened.
func Build(ctx context.Context, cfg config.Config) (*App, error) {
	a := &App{cfg: cfg}
	if err := a.wire(ctx); err != nil {
		a.Close()
		return nil, err
	}
	return a, nil
}

func (a *App) wire(ctx context.Context) error {
	// The API is closed to other applications: a token must be meant for this backend and issued to this app.
	verifier, err := auth.NewVerifier(auth.Config{
		Issuer:         a.cfg.Issuer,
		Audience:       a.cfg.Audience,
		JWKSURL:        a.cfg.JWKSURL,
		AllowedClients: []string{appID},
	})
	if err != nil {
		return err
	}
	if err := verifier.Warm(ctx); err != nil {
		slog.Warn("sso keys not loaded at start, will retry on demand", "err", err)
	}

	pool, err := db.Open(ctx, a.cfg.DatabaseURL)
	if err != nil {
		return fmt.Errorf("database: %w", err)
	}
	a.pool = pool

	pusher := push.New(ws.NewClient(a.cfg.PushURL, appID))
	topicIssuer := ticket.NewIssuer(appID, []byte(a.cfg.TopicSecret), time.Minute)

	helloModule, err := hello.New(hello.Deps{Backend: "Go"})
	if err != nil {
		return err
	}
	// Only the two ends of the relay get this link: the sign-in and the peer client.
	peers := delegation.NewLink()
	relayModule, err := relay.New(relay.Deps{
		Self:    "Go",
		Peer:    "Rust",
		Greeter: peer.NewClient(a.cfg.PeerURL, peers),
	})
	if err != nil {
		return err
	}
	notifyModule, err := notify.New(notify.Deps{Toaster: pusher})
	if err != nil {
		return err
	}
	roomModule, err := room.New(room.Deps{Issuer: topicIssuer, Publisher: pusher})
	if err != nil {
		return err
	}
	wscommonModule, err := wscommon.New(wscommon.Deps{Pusher: pusher, Issuer: topicIssuer, Via: "Go"})
	if err != nil {
		return err
	}
	chatModule, err := chat.New(chat.Deps{
		Store:     chat.NewPostgresStore(pool),
		Issuer:    topicIssuer,
		Publisher: pusher,
		Notifier:  pusher,
	})
	if err != nil {
		return err
	}

	authenticator := api.NewBearerAuthenticator(verifier, peers)

	// The drawing board runs on the fast transport. A snapshot must fit one reliable message.
	board := draw.New(draw.NewRoom(draw.SnapshotBudget(a.cfg.Fast.MaxOutboundReliable)))
	wtTLS, certHashes, err := webTransportTLS(a.cfg.WTCertFile, a.cfg.WTKeyFile, a.cfg.Fast.PublicWebTransportURL)
	if err != nil {
		return fmt.Errorf("webtransport certificate: %w", err)
	}
	a.wtTLS = wtTLS

	fastServer, err := fast.NewServer(a.cfg.Fast, fast.Options{
		Authenticator:     api.FastAuthenticator{Verifier: verifier},
		OnConnect:         fastadapter.ServeDraw(board),
		CertificateHashes: certHashes,
		Logger:            slog.Default(),
	})
	if err != nil {
		return fmt.Errorf("fast transport: %w", err)
	}
	a.fast = fastServer

	// Support both HTTP/1.1 (Connect from Caddy and WebSocket upgrades) and unencrypted HTTP/2 (h2c)
	// so sibling services (backend-rust) can call this server directly over internal gRPC.
	var protocols http.Protocols
	protocols.SetHTTP1(true)
	protocols.SetUnencryptedHTTP2(true)

	a.http = &http.Server{
		Addr: a.cfg.Listen,
		Handler: server.New(server.Options{
			Authenticator: authenticator,
			Hello:         helloModule,
			Relay:         api.NewRelayHandler(relayModule, authenticator),
			Notify:        notifyModule,
			Rooms:         roomModule,
			WsCommon:      wscommonModule,
			Chat:          chatModule,
			Fast:          fastServer,
			Ready:         pool.Ping,
		}),
		Protocols:         &protocols,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       15 * time.Second,
		WriteTimeout:      30 * time.Second,
		IdleTimeout:       60 * time.Second,
	}
	return nil
}

// Run serves the HTTP API and, when it is configured, the WebTransport listener, until ctx ends. It then shuts
// the HTTP server down. It returns the error that stopped the HTTP server, if any.
func (a *App) Run(ctx context.Context) error {
	go func() {
		<-ctx.Done()
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_ = a.http.Shutdown(shutdownCtx)
	}()

	if a.cfg.WTListen != "" && a.wtTLS != nil {
		go func() {
			slog.Info("webtransport listening", "addr", a.cfg.WTListen, "public_url", a.cfg.Fast.PublicWebTransportURL)
			if err := a.fast.ServeWebTransport(ctx, a.cfg.WTListen, a.wtTLS, "/draw/wt"); err != nil {
				slog.Error("webtransport", "err", err)
			}
		}()
	}

	slog.Info("sandbox listening", "addr", a.cfg.Listen, "ws_common", a.cfg.PushURL, "issuer", a.cfg.Issuer, "jwks", a.cfg.JWKSURL, "audience", a.cfg.Audience)
	if err := a.http.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		return fmt.Errorf("serve: %w", err)
	}
	return nil
}

// Close releases what Build opened. It is safe to call after a failed Build and after Run.
func (a *App) Close() {
	if a.fast != nil {
		if err := a.fast.Close(); err != nil {
			slog.Warn("fast transport close", "err", err)
		}
	}
	if a.pool != nil {
		a.pool.Close()
	}
}

// webTransportTLS returns the TLS config of the WebTransport listener and the certificate hashes GetEndpoints
// publishes. With cert and key files (production) browsers trust the certificate normally and no hashes are
// published. Without them a short-lived development certificate is generated; browsers pin its hash instead.
// No public URL means WebTransport is off and the config is nil.
func webTransportTLS(certFile, keyFile, publicURL string) (*tls.Config, func() [][]byte, error) {
	if publicURL == "" {
		return nil, nil, nil
	}
	if certFile != "" || keyFile != "" {
		conf, err := devcert.LoadFiles(certFile, keyFile)
		return conf, nil, err
	}
	hosts := []string{"localhost", "127.0.0.1", "::1"}
	if u, err := url.Parse(publicURL); err == nil && u.Hostname() != "" {
		hosts = append(hosts, u.Hostname())
	}
	set, err := devcert.New(0, hosts...)
	if err != nil {
		return nil, nil, err
	}
	return set.TLSConfig(), set.Hashes, nil
}
