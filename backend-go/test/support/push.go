package support

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"

	"connectrpc.com/connect"

	wsv1 "dim/proto-contracts/gen/go/dim/ws/v1"
	"dim/proto-contracts/gen/go/dim/ws/v1/wsv1connect"
)

// FakePush stands in for the ws-common PushService. It records what the sandbox sends to it.
// Delivered is the answer of SendToUser and PublishToTopic; Broadcast reports every listed user as reached.
type FakePush struct {
	wsv1connect.UnimplementedPushServiceHandler

	// URL is the address of the fake, for dim/ws.NewClient.
	URL       string
	Delivered bool

	mu          sync.Mutex
	failPublish bool
	publishes   []*wsv1.PublishToTopicRequest
	userPushes  []*wsv1.SendToUserRequest
	broadcasts  []*wsv1.BroadcastRequest
}

// NewFakePush starts a fake ws-common that is closed when the test ends.
func NewFakePush(t *testing.T, delivered bool) *FakePush {
	t.Helper()
	fake := &FakePush{Delivered: delivered}
	mux := http.NewServeMux()
	mux.Handle(wsv1connect.NewPushServiceHandler(fake))
	srv := httptest.NewUnstartedServer(mux)
	var protocols http.Protocols
	protocols.SetHTTP1(true)
	protocols.SetUnencryptedHTTP2(true)
	srv.Config.Protocols = &protocols
	srv.Start()
	t.Cleanup(srv.Close)
	fake.URL = srv.URL
	return fake
}

// SetFailPublish makes PublishToTopic fail, as when ws-common is down.
func (f *FakePush) SetFailPublish(fail bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.failPublish = fail
}

// PublishToTopic records the request, or fails while SetFailPublish is on.
func (f *FakePush) PublishToTopic(_ context.Context, req *connect.Request[wsv1.PublishToTopicRequest]) (*connect.Response[wsv1.PublishToTopicResponse], error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.failPublish {
		return nil, connect.NewError(connect.CodeUnavailable, errors.New("ws-common is down"))
	}
	f.publishes = append(f.publishes, req.Msg)
	return connect.NewResponse(&wsv1.PublishToTopicResponse{Delivered: f.Delivered}), nil
}

// SendToUser records the request.
func (f *FakePush) SendToUser(_ context.Context, req *connect.Request[wsv1.SendToUserRequest]) (*connect.Response[wsv1.SendToUserResponse], error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.userPushes = append(f.userPushes, req.Msg)
	return connect.NewResponse(&wsv1.SendToUserResponse{Delivered: f.Delivered}), nil
}

// Broadcast records the request and reports every listed user as reached.
func (f *FakePush) Broadcast(_ context.Context, req *connect.Request[wsv1.BroadcastRequest]) (*connect.Response[wsv1.BroadcastResponse], error) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.broadcasts = append(f.broadcasts, req.Msg)
	return connect.NewResponse(&wsv1.BroadcastResponse{DeliveredUsers: uint32(len(req.Msg.GetUserIds()))}), nil
}

// Publishes returns the topic publishes received so far, in order.
func (f *FakePush) Publishes() []*wsv1.PublishToTopicRequest {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]*wsv1.PublishToTopicRequest(nil), f.publishes...)
}

// UserPushes returns the per-user pushes received so far, in order.
func (f *FakePush) UserPushes() []*wsv1.SendToUserRequest {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]*wsv1.SendToUserRequest(nil), f.userPushes...)
}

// Broadcasts returns the broadcasts received so far, in order.
func (f *FakePush) Broadcasts() []*wsv1.BroadcastRequest {
	f.mu.Lock()
	defer f.mu.Unlock()
	return append([]*wsv1.BroadcastRequest(nil), f.broadcasts...)
}
