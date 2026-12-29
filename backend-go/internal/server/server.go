// Package server exposes the sandbox Connect API under /api.
package server

import (
	"context"
	"log/slog"
	"net/http"
	"strings"
	"time"

	"connectrpc.com/connect"

	"dim/app-sandbox-backend/gen/sandbox/chat/v1/chatv1connect"
	"dim/app-sandbox-backend/gen/sandbox/hello/v1/hellov1connect"
	"dim/app-sandbox-backend/gen/sandbox/notify/v1/notifyv1connect"
	"dim/app-sandbox-backend/gen/sandbox/relay/v1/relayv1connect"
	"dim/app-sandbox-backend/gen/sandbox/room/v1/roomv1connect"
	"dim/app-sandbox-backend/gen/sandbox/wscommon/v1/wscommonv1connect"
	"dim/app-sandbox-backend/internal/api"
	"dim/fast"
)

// Options are the ready modules and the authenticator of the sandbox API. The composition root builds them.
type Options struct {
	// Authenticator answers who sent each API request.
	Authenticator api.Authenticator
	// Hello greets callers. Nil leaves the Hello service unmounted.
	Hello api.HelloService
	// Relay asks the sibling backend over internal gRPC. Nil leaves Relay unmounted. It comes as a ready handler:
	// it alone also needs the original token of the caller.
	Relay *api.RelayHandler
	// Notify sends toasts to the caller's sockets. Nil leaves the Notify service unmounted.
	Notify api.NotifyService
	// Rooms issues topic tickets and publishes into the demo room. Nil leaves Room unmounted.
	Rooms api.RoomService
	// WsCommon exercises SendToUser / Broadcast. Nil leaves the service unmounted.
	WsCommon api.WsCommonService
	// Chat is open rooms and DMs. Nil leaves the service unmounted.
	Chat api.ChatService
	// Fast is the fast transport server of the drawing board: its WebSocket carrier is mounted at /draw/ws and its
	// GetEndpoints service next to the other Connect services. Nil leaves the board unmounted.
	Fast *fast.Server
	// Ready checks what the API needs to answer, such as the database. Nil means the API is always ready.
	Ready func(ctx context.Context) error
}

// readyTimeout bounds one readiness check, so a hung dependency answers the probe instead of hanging it.
const readyTimeout = 2 * time.Second

// New returns the sandbox API handler mounted under /api.
func New(opts Options) http.Handler {
	interceptors := connect.WithInterceptors(api.NewAuthInterceptor(opts.Authenticator))

	mux := http.NewServeMux()
	if opts.Hello != nil {
		path, handler := hellov1connect.NewHelloHandler(api.NewHelloHandler(opts.Hello), interceptors)
		mux.Handle(path, handler)
	}
	if opts.Relay != nil {
		path, handler := relayv1connect.NewRelayHandler(opts.Relay, interceptors)
		mux.Handle(path, handler)
	}
	if opts.Notify != nil {
		path, handler := notifyv1connect.NewNotifyHandler(api.NewNotifyHandler(opts.Notify), interceptors)
		mux.Handle(path, handler)
	}
	if opts.Rooms != nil {
		path, handler := roomv1connect.NewRoomHandler(api.NewRoomHandler(opts.Rooms), interceptors)
		mux.Handle(path, handler)
	}
	if opts.WsCommon != nil {
		path, handler := wscommonv1connect.NewWsCommonHandler(api.NewWsCommonHandler(opts.WsCommon), interceptors)
		mux.Handle(path, handler)
	}
	if opts.Chat != nil {
		path, handler := chatv1connect.NewChatHandler(api.NewChatHandler(opts.Chat), interceptors)
		mux.Handle(path, handler)
	}
	if opts.Fast != nil {
		path, handler := opts.Fast.EndpointsHandler(interceptors)
		mux.Handle(path, handler)
		// The WebSocket carrier authenticates in its own first message: browsers cannot set headers on a socket.
		mux.Handle("/draw/ws", opts.Fast.WebSocketHandler())
	}

	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		// Probes are not part of the API. /healthz says the process runs; /readyz says it can serve requests.
		switch r.URL.Path {
		case "/healthz":
			w.WriteHeader(http.StatusOK)
			return
		case "/readyz":
			readyz(w, r, opts.Ready)
			return
		}
		// Serve both root paths (used by Caddy `handle_path /api/go/*` and internal gRPC peers)
		// and `/api/*` paths (kept for tests and direct local calls).
		if strings.HasPrefix(r.URL.Path, "/api/") || r.URL.Path == "/api" {
			r2 := r.Clone(r.Context())
			r2.URL.Path = strings.TrimPrefix(r.URL.Path, "/api")
			if r2.URL.Path == "" {
				r2.URL.Path = "/"
			}
			mux.ServeHTTP(w, r2)
			return
		}
		mux.ServeHTTP(w, r)
	})
}

// readyz answers 503 when a check fails, so a load balancer stops sending traffic while the database is down.
func readyz(w http.ResponseWriter, r *http.Request, check func(ctx context.Context) error) {
	if check != nil {
		ctx, cancel := context.WithTimeout(r.Context(), readyTimeout)
		defer cancel()
		if err := check(ctx); err != nil {
			slog.WarnContext(r.Context(), "readiness check failed", "err", err)
			http.Error(w, "not ready", http.StatusServiceUnavailable)
			return
		}
	}
	w.WriteHeader(http.StatusOK)
}
