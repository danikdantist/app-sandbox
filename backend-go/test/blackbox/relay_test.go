package blackbox_test

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"connectrpc.com/connect"

	relayv1 "dim/app-sandbox-backend/gen/sandbox/relay/v1"
	"dim/app-sandbox-backend/gen/sandbox/relay/v1/relayv1connect"
	"dim/app-sandbox-backend/internal/adapters/peer"
	"dim/app-sandbox-backend/internal/api"
	"dim/app-sandbox-backend/internal/modules/hello"
	"dim/app-sandbox-backend/internal/modules/relay"
	"dim/app-sandbox-backend/internal/platform/delegation"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
)

func TestRelayCallsPeerOverGRPCAndForwardsToken(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	peers := delegation.NewLink()
	authenticator := api.NewBearerAuthenticator(support.NewVerifier(t, sso), peers)
	fixed := func() time.Time { return time.Date(2026, 11, 26, 12, 34, 56, 0, time.UTC) }

	// Simulated Rust peer serving Hello.Greet over h2c gRPC with the same authenticator.
	peerHello, err := hello.New(hello.Deps{Backend: "Rust", Now: fixed})
	if err != nil {
		t.Fatal(err)
	}
	peerSrv := httptest.NewUnstartedServer(server.New(server.Options{
		Authenticator: authenticator,
		Hello:         peerHello,
	}))
	var peerProtocols http.Protocols
	peerProtocols.SetHTTP1(true)
	peerProtocols.SetUnencryptedHTTP2(true)
	peerSrv.Config.Protocols = &peerProtocols
	peerSrv.Start()
	defer peerSrv.Close()

	relayMod, err := relay.New(relay.Deps{
		Self:    "Go",
		Peer:    "Rust",
		Greeter: peer.NewClient(peerSrv.URL, peers),
	})
	if err != nil {
		t.Fatal(err)
	}
	handler := server.New(server.Options{Authenticator: authenticator, Relay: api.NewRelayHandler(relayMod, authenticator)})
	client := relayv1connect.NewRelayClient(support.HandlerClient(handler), support.APIBase)

	req := connect.NewRequest(&relayv1.AskPeerRequest{})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "alice"))
	resp, err := client.AskPeer(context.Background(), req)
	if err != nil {
		t.Fatalf("AskPeer: %v", err)
	}
	wantPeer := "Привет, я Rust, сейчас 12:34:56"
	if resp.Msg.GetPeerMessage() != wantPeer {
		t.Fatalf("peer_message = %q, want %q", resp.Msg.GetPeerMessage(), wantPeer)
	}
	if !strings.Contains(resp.Msg.GetMessage(), "Привет, я Go, который попросил Rust: "+wantPeer) {
		t.Fatalf("message = %q", resp.Msg.GetMessage())
	}
}

func TestRelayReturnsUnavailableWhenPeerMissing(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	relayMod, err := relay.New(relay.Deps{
		Self:    "Go",
		Peer:    "Rust",
		Greeter: peer.NewClient("", delegation.NewLink()),
	})
	if err != nil {
		t.Fatal(err)
	}
	authenticator := support.NewAuthenticator(t, sso)
	handler := server.New(server.Options{Authenticator: authenticator, Relay: api.NewRelayHandler(relayMod, authenticator)})
	client := relayv1connect.NewRelayClient(support.HandlerClient(handler), support.APIBase)

	req := connect.NewRequest(&relayv1.AskPeerRequest{})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "alice"))
	_, err = client.AskPeer(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeUnavailable {
		t.Fatalf("code = %v, want Unavailable", connect.CodeOf(err))
	}
}
