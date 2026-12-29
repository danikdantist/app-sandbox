package blackbox_test

import (
	"context"
	"net"
	"net/http"
	"testing"
	"time"

	"connectrpc.com/connect"

	"dim/app-sandbox-backend/gen/sandbox/hello/v1/hellov1connect"
	"dim/app-sandbox-backend/internal/app"
	"dim/app-sandbox-backend/internal/config"
	"dim/app-sandbox-backend/test/support"
	fastv1 "dim/fast/gen/dim/fast/v1"
)

// The other tests build their own verifier. This one runs the sandbox as cmd/sandbox does, so it notices when the
// composition root accepts tokens it should not.
func TestTheRunningSandboxAcceptsOnlyItsOwnTokens(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	baseURL := runSandbox(t, map[string]string{
		"SSO_ISSUER":           sso.URL,
		"SSO_JWKS_URL":         sso.JWKSURL(),
		"WS_COMMON_GRPC_URL":   "http://127.0.0.1:1",
		"WS_TOPIC_HMAC_SECRET": "secret",
		"SANDBOX_DATABASE_URL": support.FreshDatabase(t),
		"SANDBOX_WT_LISTEN":    "",
	})
	client := hellov1connect.NewHelloClient(http.DefaultClient, baseURL+"/api")

	own := support.TokenSpec{
		Kid: "k1", Signer: signer, Issuer: sso.URL, Audience: "api://app-sandbox", Client: "app-sandbox",
		Expires: time.Now().Add(time.Minute),
	}
	otherClient, otherAudience := own, own
	otherClient.Client = "app-other"
	otherAudience.Audience = "api://ws"

	for name, tc := range map[string]struct {
		spec     support.TokenSpec
		accepted bool
	}{
		"own token":        {own, true},
		"another client":   {otherClient, false},
		"another audience": {otherAudience, false},
	} {
		t.Run(name, func(t *testing.T) {
			token := support.Mint(t, tc.spec)
			wantCode, wantStatus := connect.Code(0), fastv1.AuthStatus_AUTH_STATUS_OK
			if !tc.accepted {
				wantCode, wantStatus = connect.CodeUnauthenticated, fastv1.AuthStatus_AUTH_STATUS_UNAUTHENTICATED
			}
			_, err := callGreet(t, client, "Bearer "+token)
			if (err == nil) != tc.accepted || (err != nil && connect.CodeOf(err) != wantCode) {
				t.Errorf("API: err = %v, want code %v", err, wantCode)
			}
			if res := dialBoard(t, baseURL).auth(token); res.Status != wantStatus {
				t.Errorf("drawing board: status = %v, want %v", res.Status, wantStatus)
			}
		})
	}
}

// runSandbox builds the application from the environment, serves it until the test ends and returns its address.
func runSandbox(t *testing.T, env map[string]string) string {
	t.Helper()
	free, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := free.Addr().String()
	_ = free.Close()
	env["SANDBOX_LISTEN"] = address

	cfg, err := config.FromLookup(func(key string) (string, bool) {
		value, ok := env[key]
		return value, ok
	})
	if err != nil {
		t.Fatal(err)
	}
	sandbox, err := app.Build(t.Context(), cfg)
	if err != nil {
		t.Fatal(err)
	}
	ctx, stop := context.WithCancel(context.Background())
	stopped := make(chan error, 1)
	go func() { stopped <- sandbox.Run(ctx) }()
	t.Cleanup(func() {
		stop()
		if err := <-stopped; err != nil {
			t.Errorf("the sandbox stopped with %v", err)
		}
		sandbox.Close()
	})

	baseURL := "http://" + address
	for deadline := time.Now().Add(5 * time.Second); ; time.Sleep(10 * time.Millisecond) {
		resp, err := http.Get(baseURL + "/readyz")
		if err == nil {
			_ = resp.Body.Close()
			if resp.StatusCode == http.StatusOK {
				return baseURL
			}
		}
		if time.Now().After(deadline) {
			t.Fatalf("the sandbox is not ready: %v", err)
		}
	}
}
