package blackbox_test

import (
	"context"
	"net/http"
	"testing"
	"time"

	"connectrpc.com/connect"

	roomv1 "dim/app-sandbox-backend/gen/sandbox/room/v1"
	"dim/app-sandbox-backend/gen/sandbox/room/v1/roomv1connect"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/modules/room"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/ws"
	"dim/ws/ticket"
)

func roomAPI(t *testing.T, sso *support.SSO, pushURL, secret string) http.Handler {
	t.Helper()
	pusher := push.New(ws.NewClient(pushURL, "app-sandbox"))
	module, err := room.New(room.Deps{
		Issuer:    ticket.NewIssuer("app-sandbox", []byte(secret), time.Minute),
		Publisher: pusher,
		Now:       func() time.Time { return support.FixedNow },
	})
	if err != nil {
		t.Fatal(err)
	}
	return server.New(server.Options{
		Authenticator: support.NewAuthenticator(t, sso),
		Rooms:         module,
	})
}

func roomClient(handler http.Handler) roomv1connect.RoomClient {
	return roomv1connect.NewRoomClient(support.HandlerClient(handler), support.APIBase)
}

func TestAuthorizeTopicIssuesATicketForTheDemoRoom(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	secret := "sandbox-secret"
	push := support.NewFakePush(t, true)
	client := roomClient(roomAPI(t, sso, push.URL, secret))
	issuer := ticket.NewIssuer("app-sandbox", []byte(secret), time.Minute)

	req := connect.NewRequest(&roomv1.AuthorizeTopicRequest{Topic: room.DemoTopic, SessionId: "s-abc"})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	resp, err := client.AuthorizeTopic(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if err := issuer.Verify(resp.Msg.GetTicket(), "s-abc", room.DemoTopic); err != nil {
		t.Fatalf("ticket: %v", err)
	}
}

func TestAuthorizeTopicRefusesAnotherTopicAndMissingToken(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := roomClient(roomAPI(t, sso, push.URL, "secret"))
	token := sso.Token(t, "k1", signer, "user-1")

	req := connect.NewRequest(&roomv1.AuthorizeTopicRequest{Topic: "users:55:events", SessionId: "s-1"})
	req.Header().Set("Authorization", "Bearer "+token)
	_, err := client.AuthorizeTopic(context.Background(), req)
	if connect.CodeOf(err) != connect.CodePermissionDenied {
		t.Fatalf("code = %v", connect.CodeOf(err))
	}

	_, err = client.AuthorizeTopic(context.Background(), connect.NewRequest(&roomv1.AuthorizeTopicRequest{Topic: room.DemoTopic, SessionId: "s-1"}))
	if connect.CodeOf(err) != connect.CodeUnauthenticated {
		t.Fatalf("code = %v", connect.CodeOf(err))
	}
}

// TestAuthorizeTopicRefusesAnEmptySession: a ticket is never bound to an empty session id.
func TestAuthorizeTopicRefusesAnEmptySession(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := roomClient(roomAPI(t, sso, push.URL, "secret"))

	req := connect.NewRequest(&roomv1.AuthorizeTopicRequest{Topic: room.DemoTopic, SessionId: ""})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	_, err := client.AuthorizeTopic(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument; err %v", connect.CodeOf(err), err)
	}
}

func TestPublishDemoCallsWsCommon(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := roomClient(roomAPI(t, sso, push.URL, "secret"))

	req := connect.NewRequest(&roomv1.PublishDemoRequest{})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	resp, err := client.PublishDemo(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if !resp.Msg.GetDelivered() {
		t.Fatal("delivered")
	}
	published := push.Publishes()
	if len(published) != 1 || published[0].GetTopic() != room.DemoTopic || published[0].GetAppId() != "app-sandbox" {
		t.Fatalf("push = %#v", published)
	}
}
