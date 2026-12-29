package blackbox_test

import (
	"context"
	"errors"
	"net/http"
	"testing"

	"connectrpc.com/connect"

	notifyv1 "dim/app-sandbox-backend/gen/sandbox/notify/v1"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/auth"
	"dim/ws"
)

// userHeader signs a request in with the name of the user in a header, without keys or tokens.
type userHeader struct{}

func (userHeader) Authenticate(_ context.Context, header http.Header) (auth.UserID, error) {
	name := header.Get("X-Test-User")
	if name == "" {
		return auth.UserID{}, errors.New("secret cause")
	}
	return auth.ParseUserID(name)
}

// The handlers know only the Authenticator, so any way to sign in works.
func TestHandlersWorkWithAnyAuthenticator(t *testing.T) {
	wsCommon := support.NewFakePush(t, true)
	client := notifyClient(server.New(server.Options{
		Authenticator: userHeader{},
		Notify:        newNotifyModule(t, push.New(ws.NewClient(wsCommon.URL, "app-sandbox"))),
	}))

	req := connect.NewRequest(&notifyv1.SendToastRequest{})
	req.Header().Set("X-Test-User", "alice")
	if _, err := client.SendToast(context.Background(), req); err != nil {
		t.Fatal(err)
	}
	if pushes := wsCommon.UserPushes(); len(pushes) != 1 || pushes[0].GetUserId() != "alice" {
		t.Fatalf("pushes = %v, want one for alice", pushes)
	}

	_, err := client.SendToast(context.Background(), connect.NewRequest(&notifyv1.SendToastRequest{}))
	if connect.CodeOf(err) != connect.CodeUnauthenticated || err.Error() != "unauthenticated: authentication failed" {
		t.Fatalf("err = %v, want a refusal without its cause", err)
	}
}
