// Package peer adapts the sibling backend's gRPC Hello service to the relay.PeerGreeter port.
package peer

import (
	"context"
	"fmt"
	"net/http"
	"time"

	"connectrpc.com/connect"

	hellov1 "dim/app-sandbox-backend/gen/sandbox/hello/v1"
	"dim/app-sandbox-backend/gen/sandbox/hello/v1/hellov1connect"
	"dim/app-sandbox-backend/internal/modules/relay"
)

const callTimeout = 3 * time.Second

// Client calls Hello.Greet on the sibling backend over internal gRPC (h2c).
type Client struct {
	hello hellov1connect.HelloClient
}

// NewClient builds a peer gRPC client targeting baseURL (for example http://127.0.0.1:8102).
// An empty baseURL returns a client that reports ErrPeerUnavailable.
func NewClient(baseURL string) *Client {
	if baseURL == "" {
		return &Client{}
	}
	return NewClientWithHTTP(newH2CClient(), baseURL)
}

// NewClientWithHTTP builds a peer gRPC client using a custom HTTP client (for tests).
func NewClientWithHTTP(httpClient *http.Client, baseURL string) *Client {
	return &Client{
		hello: hellov1connect.NewHelloClient(httpClient, baseURL, connect.WithGRPC()),
	}
}

// GreetPeer invokes Hello.Greet on the sibling backend, forwarding the caller's bearer token.
func (c *Client) GreetPeer(ctx context.Context, bearerToken string) (string, error) {
	if c.hello == nil {
		return "", relay.ErrPeerUnavailable
	}
	ctx, cancel := context.WithTimeout(ctx, callTimeout)
	defer cancel()
	req := connect.NewRequest(&hellov1.GreetRequest{})
	if bearerToken != "" {
		req.Header().Set("Authorization", "Bearer "+bearerToken)
	}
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
