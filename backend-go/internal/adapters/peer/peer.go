// Package peer adapts the sibling backend's gRPC Hello service to the relay.PeerGreeter port.
package peer

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"time"

	"connectrpc.com/connect"

	hellov1 "dim/app-sandbox-backend/gen/sandbox/hello/v1"
	"dim/app-sandbox-backend/gen/sandbox/hello/v1/hellov1connect"
	"dim/app-sandbox-backend/internal/modules/relay"
	"dim/app-sandbox-backend/internal/platform/delegation"
)

const callTimeout = 3 * time.Second

// Client calls Hello.Greet on the sibling backend over internal gRPC (h2c).
type Client struct {
	hello   hellov1connect.HelloClient
	callers *delegation.Link
}

// NewClient builds a peer gRPC client targeting baseURL (for example http://127.0.0.1:8102).
// An empty baseURL returns a client that reports ErrPeerUnavailable. The client acts for callers sealed with callers.
func NewClient(baseURL string, callers *delegation.Link) *Client {
	if baseURL == "" {
		return &Client{}
	}
	return NewClientWithHTTP(newH2CClient(), baseURL, callers)
}

// NewClientWithHTTP builds a peer gRPC client using a custom HTTP client (for tests).
func NewClientWithHTTP(httpClient *http.Client, baseURL string, callers *delegation.Link) *Client {
	return &Client{
		hello:   hellov1connect.NewHelloClient(httpClient, baseURL, connect.WithGRPC()),
		callers: callers,
	}
}

// GreetPeer invokes Hello.Greet on the sibling backend with the access token of the caller.
func (c *Client) GreetPeer(ctx context.Context, caller delegation.Caller) (string, error) {
	if c.hello == nil {
		return "", relay.ErrPeerUnavailable
	}
	token, ok := c.callers.Open(caller)
	if !ok {
		return "", errors.New("peer hello: the caller was not sealed for this client")
	}
	ctx, cancel := context.WithTimeout(ctx, callTimeout)
	defer cancel()
	req := connect.NewRequest(&hellov1.GreetRequest{})
	req.Header().Set("Authorization", "Bearer "+token)
	resp, err := c.hello.Greet(ctx, req)
	if err != nil {
		return "", fmt.Errorf("peer hello: %w", err)
	}
	return resp.Msg.GetMessage(), nil
}

func newH2CClient() *http.Client {
	var protocols http.Protocols
	protocols.SetUnencryptedHTTP2(true)
	return &http.Client{Transport: &http.Transport{Protocols: &protocols}}
}
