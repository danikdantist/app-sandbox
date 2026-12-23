package config_test

import (
	"strings"
	"testing"

	"dim/app-sandbox-backend/internal/config"
)

// env turns a map into the lookup the config reads through.
func env(values map[string]string) func(string) (string, bool) {
	return func(key string) (string, bool) {
		v, ok := values[key]
		return v, ok
	}
}

func required() map[string]string {
	return map[string]string{
		"SSO_ISSUER":            "https://sso.example.test/",
		"WS_COMMON_GRPC_URL":    "http://ws-common:50051",
		"WS_TOPIC_HMAC_SECRET":  "secret",
		"SANDBOX_DATABASE_URL":  "postgres://localhost/sandbox",
		"SANDBOX_WT_LISTEN":     "",
		"SANDBOX_WS_PUBLIC_URL": "",
		"SANDBOX_WT_PUBLIC_URL": "",
	}
}

func TestFromLookupAppliesDefaultsAndTrimsTheIssuer(t *testing.T) {
	cfg, err := config.FromLookup(env(required()))
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Issuer != "https://sso.example.test" {
		t.Fatalf("issuer = %q, want the trailing slash removed", cfg.Issuer)
	}
	if cfg.JWKSURL != "https://sso.example.test/.well-known/jwks.json" {
		t.Fatalf("jwks = %q", cfg.JWKSURL)
	}
	if cfg.Listen != "127.0.0.1:8100" || cfg.Audience != "api://app-sandbox" {
		t.Fatalf("defaults: listen=%q audience=%q", cfg.Listen, cfg.Audience)
	}
	if cfg.WTListen != "" {
		t.Fatalf("WTListen = %q, want off because the variable is set to empty", cfg.WTListen)
	}
}

func TestFromLookupWebTransportDefaultsToLoopbackWhenUnset(t *testing.T) {
	values := required()
	delete(values, "SANDBOX_WT_LISTEN")
	cfg, err := config.FromLookup(env(values))
	if err != nil {
		t.Fatal(err)
	}
	if cfg.WTListen != "127.0.0.1:8101" {
		t.Fatalf("WTListen = %q", cfg.WTListen)
	}
}

func TestFromLookupNamesTheMissingVariable(t *testing.T) {
	for _, key := range []string{"SSO_ISSUER", "WS_COMMON_GRPC_URL", "WS_TOPIC_HMAC_SECRET", "SANDBOX_DATABASE_URL"} {
		values := required()
		delete(values, key)
		_, err := config.FromLookup(env(values))
		if err == nil || !strings.HasPrefix(err.Error(), key) {
			t.Fatalf("missing %s: err = %v", key, err)
		}
	}
}
