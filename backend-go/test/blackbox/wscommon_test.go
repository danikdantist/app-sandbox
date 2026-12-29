package blackbox_test

import (
	"context"
	"net/http"
	"testing"
	"time"

	"connectrpc.com/connect"

	wscommonv1 "dim/app-sandbox-backend/gen/sandbox/wscommon/v1"
	"dim/app-sandbox-backend/gen/sandbox/wscommon/v1/wscommonv1connect"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/modules/wscommon"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/ws"
	"dim/ws/ticket"
)

func newAPIWithWsCommon(t *testing.T, sso *support.SSO, pushFake *support.FakePush) http.Handler {
	t.Helper()
	pusher := push.New(ws.NewClient(pushFake.URL, "app-sandbox"))
	issuer := ticket.NewIssuer("app-sandbox", []byte("test-secret"), time.Minute)
	module, err := wscommon.New(wscommon.Deps{Pusher: pusher, Issuer: issuer, Via: "Go", Now: func() time.Time { return support.FixedNow }})
	if err != nil {
		t.Fatal(err)
	}
	return server.New(server.Options{
		Authenticator: support.NewAuthenticator(t, sso),
		WsCommon:      module,
	})
}

func wsCommonClient(handler http.Handler) wscommonv1connect.WsCommonClient {
	return wscommonv1connect.NewWsCommonClient(support.HandlerClient(handler), support.APIBase)
}

func TestEchoCallsSendToUser(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := wsCommonClient(newAPIWithWsCommon(t, sso, push))

	req := connect.NewRequest(&wscommonv1.EchoRequest{})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	resp, err := client.Echo(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if !resp.Msg.GetDelivered() {
		t.Fatal("expected delivered")
	}
	got := push.UserPushes()
	if len(got) != 1 {
		t.Fatalf("SendToUser calls: %d", len(got))
	}
	if got[0].GetUserId() != "user-1" || got[0].GetEventType() != "echo" {
		t.Fatalf("unexpected request: %+v", got[0])
	}
}

func TestEchoManyCallsBroadcast(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := wsCommonClient(newAPIWithWsCommon(t, sso, push))

	req := connect.NewRequest(&wscommonv1.EchoManyRequest{UserIds: []string{"a", "b"}})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	resp, err := client.EchoMany(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if resp.Msg.GetDeliveredUsers() != 2 {
		t.Fatalf("delivered_users=%d", resp.Msg.GetDeliveredUsers())
	}
	if n := len(push.Broadcasts()); n != 1 {
		t.Fatalf("Broadcast calls: %d", n)
	}
}

// TestEchoManyRefusesABlankUserID: one blank id refuses the whole request and nothing is broadcast.
func TestEchoManyRefusesABlankUserID(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := wsCommonClient(newAPIWithWsCommon(t, sso, push))

	req := connect.NewRequest(&wscommonv1.EchoManyRequest{UserIds: []string{"a", "  "}})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	_, err := client.EchoMany(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want InvalidArgument (err=%v)", connect.CodeOf(err), err)
	}
	if n := len(push.Broadcasts()); n != 0 {
		t.Fatalf("Broadcast calls: %d, want 0", n)
	}
}

func TestAuthorizeLabIssuesTicket(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := wsCommonClient(newAPIWithWsCommon(t, sso, push))

	req := connect.NewRequest(&wscommonv1.AuthorizeLabRequest{SessionId: "s-1"})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	resp, err := client.AuthorizeLab(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Msg.GetTicket()) == 0 || resp.Msg.GetExpUnix() == 0 {
		t.Fatalf("empty ticket: %+v", resp.Msg)
	}
}

// TestAuthorizeLabRefusesAnEmptySession: the lab ticket is never bound to an empty session id.
func TestAuthorizeLabRefusesAnEmptySession(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := wsCommonClient(newAPIWithWsCommon(t, sso, push))

	req := connect.NewRequest(&wscommonv1.AuthorizeLabRequest{SessionId: "   "})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	_, err := client.AuthorizeLab(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument; err %v", connect.CodeOf(err), err)
	}
}
