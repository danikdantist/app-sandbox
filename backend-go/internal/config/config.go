// Package config reads the environment of the sandbox process into one typed value. Every required variable is
// checked here, and every error names the variable that is missing.
package config

import (
	"errors"
	"os"
	"strings"

	"dim/fast"
)

// Config is everything the sandbox process reads from its environment.
type Config struct {
	// Listen is the HTTP address of the Connect API and the WebSocket carrier.
	Listen string
	// Issuer is the public https origin of the SSO. Tokens must name it.
	Issuer string
	// JWKSURL is where the SSO publishes its signing keys.
	JWKSURL string
	// Audience is the audience every access token must carry.
	Audience string
	// PushURL is the internal gRPC address of ws-common.
	PushURL string
	// PeerURL is the internal gRPC address of the sibling backend (Rust). Empty disables relay calls.
	PeerURL string
	// TopicSecret is the topic ticket secret shared with ws-common for this app.
	TopicSecret string
	// DatabaseURL is the Postgres URL of the sandbox database.
	DatabaseURL string
	// WTListen is the UDP address of WebTransport; empty turns the listener off.
	WTListen string
	// WTCertFile and WTKeyFile are the production certificate; empty means a development certificate.
	WTCertFile string
	WTKeyFile  string
	// Fast is the fast transport configuration with defaults applied.
	Fast fast.Config
}

// Load reads the process environment.
func Load() (Config, error) {
	return FromLookup(os.LookupEnv)
}

// FromLookup reads the configuration through lookup, which has the same contract as os.LookupEnv. It is the seam
// that the tests use.
func FromLookup(lookup func(string) (string, bool)) (Config, error) {
	get := func(key string) string {
		value, _ := lookup(key)
		return value
	}
	getOr := func(key, fallback string) string {
		if value := get(key); value != "" {
			return value
		}
		return fallback
	}

	cfg := Config{
		Listen:      getOr("SANDBOX_LISTEN", "127.0.0.1:8100"),
		Issuer:      strings.TrimSuffix(get("SSO_ISSUER"), "/"),
		Audience:    getOr("SANDBOX_AUDIENCE", "api://app-sandbox"),
		PushURL:     get("WS_COMMON_GRPC_URL"),
		PeerURL:     get("PEER_GRPC_URL"),
		TopicSecret: get("WS_TOPIC_HMAC_SECRET"),
		DatabaseURL: get("SANDBOX_DATABASE_URL"),
		WTCertFile:  get("SANDBOX_WT_CERT_FILE"),
		WTKeyFile:   get("SANDBOX_WT_KEY_FILE"),
	}
	switch {
	case cfg.Issuer == "":
		return Config{}, errors.New("SSO_ISSUER is required: the public https origin of the SSO")
	case cfg.PushURL == "":
		return Config{}, errors.New("WS_COMMON_GRPC_URL is required: the internal gRPC address of ws-common")
	case cfg.TopicSecret == "":
		return Config{}, errors.New("WS_TOPIC_HMAC_SECRET is required: the topic ticket secret shared with ws-common for this app")
	case cfg.DatabaseURL == "":
		return Config{}, errors.New("SANDBOX_DATABASE_URL is required: Postgres URL for the sandbox database")
	}
	cfg.JWKSURL = getOr("SSO_JWKS_URL", cfg.Issuer+"/.well-known/jwks.json")

	// WebTransport is UDP and does not go through Caddy. Setting the variable to an empty value turns it off.
	if wtListen, set := lookup("SANDBOX_WT_LISTEN"); set {
		cfg.WTListen = wtListen
	} else {
		cfg.WTListen = "127.0.0.1:8101"
	}

	cfg.Fast = fast.Config{
		PublicWebSocketURL:    get("SANDBOX_WS_PUBLIC_URL"),
		PublicWebTransportURL: get("SANDBOX_WT_PUBLIC_URL"),
	}.WithDefaults()
	return cfg, nil
}
