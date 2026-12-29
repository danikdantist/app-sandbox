package blackbox_test

import (
	"context"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"connectrpc.com/connect"

	notifyv1 "dim/app-sandbox-backend/gen/sandbox/notify/v1"
	"dim/app-sandbox-backend/gen/sandbox/notify/v1/notifyv1connect"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/modules/notify"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/ws"
	"dim/ws/envelope"
)

func notifyClient(handler http.Handler) notifyv1connect.NotifyClient {
	return notifyv1connect.NewNotifyClient(support.HandlerClient(handler), support.APIBase)
}

func newAPIWithNotify(t *testing.T, sso *support.SSO, wsCommon *support.FakePush) http.Handler {
	t.Helper()
	return server.New(server.Options{
		Authenticator: support.NewAuthenticator(t, sso),
		Notify:        newNotifyModule(t, push.New(ws.NewClient(wsCommon.URL, "app-sandbox"))),
	})
}

// newNotifyModule builds the notify module over notifier and fails the test when it cannot be built.
func newNotifyModule(t *testing.T, notifier notify.Toaster) *notify.Module {
	t.Helper()
	module, err := notify.New(notify.Deps{Toaster: notifier, Now: func() time.Time { return support.FixedNow }})
	if err != nil {
		t.Fatal(err)
	}
	return module
}

func sendToast(client notifyv1connect.NotifyClient, authorization string) (*notifyv1.SendToastResponse, error) {
	req := connect.NewRequest(&notifyv1.SendToastRequest{})
	if authorization != "" {
		req.Header().Set("Authorization", authorization)
	}
	resp, err := client.SendToast(context.Background(), req)
	if err != nil {
		return nil, err
	}
	return resp.Msg, nil
}

func TestSendToastPushesAToastForTheCaller(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	wsCommon := support.NewFakePush(t, true)
	client := notifyClient(newAPIWithNotify(t, sso, wsCommon))

	resp, err := sendToast(client, "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	if err != nil {
		t.Fatal(err)
	}
	if !resp.GetDelivered() {
		t.Error("delivered = false, want true")
	}

	requests := wsCommon.UserPushes()
	if len(requests) != 1 {
		t.Fatalf("ws-common got %d pushes, want 1", len(requests))
	}
	push := requests[0]
	if push.GetUserId() != "user-1" || push.GetAppId() != "app-sandbox" || push.GetEventType() != "notify" {
		t.Errorf("push = user %q app %q event %q", push.GetUserId(), push.GetAppId(), push.GetEventType())
	}
	if push.GetEnvelope().GetType() != "sandbox.notify.v1.Toast" {
		t.Errorf("envelope type = %q", push.GetEnvelope().GetType())
	}
	toast, err := envelope.Unpack[*notifyv1.Toast](push.GetEnvelope())
	if err != nil {
		t.Fatal(err)
	}
	if want := "Привет, я пришёл из WS (10:00:07)"; toast.GetText() != want {
		t.Errorf("text = %q, want %q", toast.GetText(), want)
	}
	if !toast.GetSentAt().AsTime().Equal(support.FixedNow) {
		t.Errorf("sent_at = %v, want %v", toast.GetSentAt().AsTime(), support.FixedNow)
	}
}

func TestSendToastReportsAnOfflineUser(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	wsCommon := support.NewFakePush(t, false)
	client := notifyClient(newAPIWithNotify(t, sso, wsCommon))

	resp, err := sendToast(client, "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	if err != nil {
		t.Fatal(err)
	}
	if resp.GetDelivered() {
		t.Error("delivered = true, want false")
	}
}

func TestSendToastNeedsAToken(t *testing.T) {
	sso := support.NewSSO(t)
	sso.Publish(t, "k1")
	wsCommon := support.NewFakePush(t, true)
	client := notifyClient(newAPIWithNotify(t, sso, wsCommon))

	for name, authorization := range map[string]string{"no header": "", "garbage": "Bearer not.a.jwt"} {
		t.Run(name, func(t *testing.T) {
			_, err := sendToast(client, authorization)
			if connect.CodeOf(err) != connect.CodeUnauthenticated {
				t.Fatalf("code = %v, want unauthenticated; err %v", connect.CodeOf(err), err)
			}
		})
	}
	if n := len(wsCommon.UserPushes()); n != 0 {
		t.Fatalf("ws-common got %d pushes without a token", n)
	}
}

func TestSendToastHidesAWsCommonFailure(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	// An address nobody listens on any more.
	closed := httptest.NewServer(http.NotFoundHandler())
	closed.Close()
	client := notifyClient(server.New(server.Options{
		Authenticator: support.NewAuthenticator(t, sso),
		Notify:        newNotifyModule(t, push.New(ws.NewClient(closed.URL, "app-sandbox"))),
	}))

	_, err := sendToast(client, "Bearer "+sso.Token(t, "k1", signer, "user-1"))
	if connect.CodeOf(err) != connect.CodeUnavailable {
		t.Fatalf("code = %v, want unavailable; err %v", connect.CodeOf(err), err)
	}
	if got := err.Error(); got != "unavailable: notifications are unavailable" {
		t.Errorf("error leaks details: %q", got)
	}
}
