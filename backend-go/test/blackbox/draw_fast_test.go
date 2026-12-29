package blackbox_test

import (
	"context"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"connectrpc.com/connect"
	"github.com/coder/websocket"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/types/known/anypb"

	drawv1 "dim/app-sandbox-backend/gen/sandbox/draw/v1"
	fastadapter "dim/app-sandbox-backend/internal/adapters/fast"
	"dim/app-sandbox-backend/internal/api"
	"dim/app-sandbox-backend/internal/modules/draw"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/fast"
	fastv1 "dim/fast/gen/dim/fast/v1"
	"dim/fast/gen/dim/fast/v1/fastv1connect"
)

// startDraw runs the whole sandbox handler with the drawing board behind a real HTTP server, as in production:
// the WebSocket carrier is reached through /api/draw/ws and authenticates with its first message.
func startDraw(t *testing.T, serverTimeout time.Duration) (*httptest.Server, func(subject string, lifetime ...time.Duration) string, fastv1connect.FastServiceClient) {
	t.Helper()
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	verifier := support.NewVerifier(t, sso)

	cfg := fast.Config{
		PublicWebSocketURL:    "wss://sandbox.test/api/draw/ws",
		PublicWebTransportURL: "https://sandbox.test:8101/draw/wt",
	}.WithDefaults()
	board := draw.New(draw.NewRoom(draw.SnapshotBudget(cfg.MaxOutboundReliable)))
	fastServer, err := fast.NewServer(cfg, fast.Options{
		Authenticator: api.FastAuthenticator{Verifier: verifier},
		OnConnect:     fastadapter.ServeDraw(board),
	})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = fastServer.Close() })

	srv := httptest.NewUnstartedServer(server.New(server.Options{Authenticator: support.NewAuthenticator(t, sso), Fast: fastServer}))
	if serverTimeout > 0 {
		srv.Config.ReadTimeout = serverTimeout
		srv.Config.WriteTimeout = serverTimeout
	}
	srv.Start()
	t.Cleanup(srv.Close)

	// The token lives five minutes unless the test asks for another lifetime.
	token := func(subject string, lifetime ...time.Duration) string {
		if len(lifetime) == 0 {
			return sso.Token(t, "k1", signer, subject)
		}
		return support.Mint(t, support.TokenSpec{
			Kid:      "k1",
			Signer:   signer,
			Issuer:   sso.URL,
			Audience: support.Audience,
			Expires:  time.Now().Add(lifetime[0]),
			Subject:  subject,
		})
	}
	client := fastv1connect.NewFastServiceClient(srv.Client(), srv.URL+"/api")
	return srv, token, client
}

// board is a browser: one WebSocket speaking the wire format of the fast transport.
type board struct {
	t    *testing.T
	conn *websocket.Conn
}

func dialBoard(t *testing.T, baseURL string) *board {
	t.Helper()
	url := "ws" + strings.TrimPrefix(baseURL, "http") + "/api/draw/ws"
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	c, _, err := websocket.Dial(ctx, url, nil)
	if err != nil {
		t.Fatal(err)
	}
	c.SetReadLimit(8 << 20)
	t.Cleanup(func() { _ = c.CloseNow() })
	return &board{t: t, conn: c}
}

func (b *board) write(lane byte, payload []byte) {
	b.t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	if err := b.conn.Write(ctx, websocket.MessageBinary, append([]byte{lane}, payload...)); err != nil {
		b.t.Fatal(err)
	}
}

// read returns the next message of one lane, skipping the other.
func (b *board) read(lane byte) []byte {
	b.t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	for {
		_, data, err := b.conn.Read(ctx)
		if err != nil {
			b.t.Fatalf("read: %v", err)
		}
		if data[0] == lane {
			return data[1:]
		}
	}
}

func (b *board) auth(token string) *fastv1.AuthResponse {
	b.t.Helper()
	raw, err := proto.Marshal(&fastv1.AuthRequest{ProtocolVersion: fast.ProtocolVersion, Credentials: []byte(token)})
	if err != nil {
		b.t.Fatal(err)
	}
	b.write(0x00, raw)
	var res fastv1.AuthResponse
	if err := proto.Unmarshal(b.read(0x00), &res); err != nil {
		b.t.Fatal(err)
	}
	return &res
}

func (b *board) command(requestID uint32, cmd proto.Message) {
	b.t.Helper()
	payload, err := anypb.New(cmd)
	if err != nil {
		b.t.Fatal(err)
	}
	raw, err := proto.Marshal(&fastv1.Envelope{RequestId: requestID, Payload: payload})
	if err != nil {
		b.t.Fatal(err)
	}
	b.write(0x00, raw)
}

func (b *board) event() *fastv1.Envelope {
	b.t.Helper()
	var env fastv1.Envelope
	if err := proto.Unmarshal(b.read(0x00), &env); err != nil {
		b.t.Fatal(err)
	}
	return &env
}

func joined(t *testing.T, srv *httptest.Server, token string) (*board, *drawv1.SnapshotEvt) {
	t.Helper()
	b := dialBoard(t, srv.URL)
	if res := b.auth(token); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatalf("auth status %v: %s", res.Status, res.Message)
	}
	b.command(1, &drawv1.JoinCmd{})
	env := b.event()
	var snap drawv1.SnapshotEvt
	if env.InReplyTo != 1 || env.Payload.UnmarshalTo(&snap) != nil {
		t.Fatalf("join was not answered with a snapshot: %v", env)
	}
	return b, &snap
}

func TestGetEndpointsNeedsATokenAndReturnsTheAddresses(t *testing.T) {
	_, token, client := startDraw(t, 0)

	if _, err := client.GetEndpoints(context.Background(), connect.NewRequest(&fastv1.GetEndpointsRequest{})); connect.CodeOf(err) != connect.CodeUnauthenticated {
		t.Fatalf("got %v, want unauthenticated", err)
	}

	req := connect.NewRequest(&fastv1.GetEndpointsRequest{})
	req.Header().Set("Authorization", "Bearer "+token("user-1"))
	res, err := client.GetEndpoints(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	if res.Msg.WebsocketUrl != "wss://sandbox.test/api/draw/ws" || res.Msg.WebtransportUrl != "https://sandbox.test:8101/draw/wt" {
		t.Fatalf("endpoints %v", res.Msg)
	}
	if res.Msg.Limits.MaxFastPayload != 1024 {
		t.Fatalf("limits %v", res.Msg.Limits)
	}
}

func TestBoardRefusesABadToken(t *testing.T) {
	srv, _, _ := startDraw(t, 0)
	b := dialBoard(t, srv.URL)
	if res := b.auth("not-a-token"); res.Status != fastv1.AuthStatus_AUTH_STATUS_UNAUTHENTICATED {
		t.Fatalf("status %v", res.Status)
	}
}

func TestTwoPlayersDrawOverWebSocket(t *testing.T) {
	srv, token, _ := startDraw(t, 0)

	alice, snapA := joined(t, srv, token("alice"))
	if snapA.Online != 1 || len(snapA.Strokes) != 0 {
		t.Fatalf("first snapshot %v", snapA)
	}
	bob, snapB := joined(t, srv, token("bob"))
	if snapB.Online != 2 || snapB.PlayerId == snapA.PlayerId {
		t.Fatalf("second snapshot %v", snapB)
	}
	var online drawv1.OnlineEvt
	if env := alice.event(); env.Payload.UnmarshalTo(&online) != nil || online.Count != 2 {
		t.Fatalf("alice was not told bob joined: %v", env)
	}

	// A draft goes on the fast lane to the other player only.
	draft := packStroke(1, false, 1, 1, 6, [2]int{10, 10}, [2]int{14, 12})
	alice.write(0x01, draft)
	got := bob.read(0x01)
	if uint32(got[0])|uint32(got[1])<<8 != snapA.PlayerId || string(got[2:]) != string(draft) {
		t.Fatalf("draft relay %v", got)
	}

	// A finished stroke is a request: alice gets the answer, bob the event.
	final := packStroke(3, true, 1, 2, 6, [2]int{10, 10}, [2]int{14, 12}, [2]int{20, 20})
	alice.command(7, &drawv1.CommitStrokeCmd{Stroke: final})
	answer := alice.event()
	var committed drawv1.StrokeCommittedEvt
	if answer.InReplyTo != 7 || answer.Payload.UnmarshalTo(&committed) != nil || string(committed.Stroke) != string(final) {
		t.Fatalf("alice's answer %v", answer)
	}
	event := bob.event()
	if event.InReplyTo != 0 || event.Payload.UnmarshalTo(&committed) != nil || committed.PlayerId != snapA.PlayerId || string(committed.Stroke) != string(final) {
		t.Fatalf("bob's event %v", event)
	}

	// A late player gets the whole board in the snapshot.
	_, snapC := joined(t, srv, token("carol"))
	if len(snapC.Strokes) != 1 || string(snapC.Strokes[0]) != string(final) {
		t.Fatalf("late snapshot %v", snapC)
	}
}

func TestBoardRejectsWhatIsNotAllowedAndKeepsTheConnection(t *testing.T) {
	srv, token, _ := startDraw(t, 0)
	b := dialBoard(t, srv.URL)
	if res := b.auth(token("alice")); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatal("auth failed")
	}

	reject := func(id uint32) string {
		env := b.event()
		var rej fastv1.RejectedEvt
		if env.InReplyTo != id || env.Payload.UnmarshalTo(&rej) != nil {
			t.Fatalf("expected a rejection of request %d, got %v", id, env)
		}
		return rej.Code
	}

	b.command(1, &drawv1.CommitStrokeCmd{Stroke: packStroke(3, false, 1, 1, 5, [2]int{1, 1})})
	if code := reject(1); code != "not_joined" {
		t.Fatalf("code %q", code)
	}
	b.command(2, &drawv1.JoinCmd{})
	b.event()
	b.command(3, &drawv1.CommitStrokeCmd{Stroke: []byte{1, 2, 3}})
	if code := reject(3); code != "invalid_stroke" {
		t.Fatalf("code %q", code)
	}
	b.command(4, &drawv1.CommitStrokeCmd{Stroke: packStroke(1, false, 1, 1, 5, [2]int{1, 1})})
	if code := reject(4); code != "invalid_stroke" {
		t.Fatalf("code %q", code)
	}
	b.command(5, &drawv1.OnlineEvt{Count: 1}) // an event type is not a command
	if code := reject(5); code != "unknown_command" {
		t.Fatalf("code %q", code)
	}
}

// http.Server has short ReadTimeout and WriteTimeout in the sandbox. A socket must outlive them.
func TestBoardSocketOutlivesTheHTTPServerTimeouts(t *testing.T) {
	srv, token, _ := startDraw(t, 300*time.Millisecond)
	b := dialBoard(t, srv.URL)
	if res := b.auth(token("alice")); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatal("auth failed")
	}
	time.Sleep(900 * time.Millisecond)
	b.command(1, &drawv1.JoinCmd{})
	if env := b.event(); env.InReplyTo != 1 {
		t.Fatalf("the connection did not survive the server timeouts: %v", env)
	}
}

// The socket lives as long as the token. A fresh token sent in time keeps it, and without one it closes.
func TestBoardSocketEndsWithItsTokenUnlessRenewed(t *testing.T) {
	srv, token, _ := startDraw(t, 0)

	// JWT NumericDate rounds expiry down to whole seconds. Give the initial
	// handshake at least one second even near a second boundary.
	const lifetime = 2 * time.Second
	renewed := dialBoard(t, srv.URL)
	if res := renewed.auth(token("alice", lifetime)); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatal("auth failed")
	}
	renewed.command(0, &fastv1.Reauth{Credentials: []byte(token("alice"))})

	expiring := dialBoard(t, srv.URL)
	earliestExpiry := time.Now().Add(lifetime).Truncate(time.Second)
	if res := expiring.auth(token("bob", lifetime)); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatal("auth failed")
	}

	// The second token expires no earlier than the original renewed token.
	// Wait for the server to close the socket. A client timeout is a failure.
	ctx, cancel := context.WithTimeout(context.Background(), lifetime+2*time.Second)
	defer cancel()
	if _, _, err := expiring.conn.Read(ctx); err == nil || ctx.Err() != nil {
		t.Fatal("the socket outlived its token")
	}
	if time.Now().Before(earliestExpiry) {
		t.Fatal("the socket closed before its token expired")
	}

	renewed.command(1, &drawv1.JoinCmd{})
	if env := renewed.event(); env.InReplyTo != 1 {
		t.Fatalf("the renewed socket did not carry on: %v", env)
	}
}

func TestBoardClosesOnRenewalOfAnotherUser(t *testing.T) {
	srv, token, _ := startDraw(t, 0)
	b := dialBoard(t, srv.URL)
	if res := b.auth(token("alice")); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatal("auth failed")
	}
	b.command(0, &fastv1.Reauth{Credentials: []byte(token("mallory"))})
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	if _, _, err := b.conn.Read(ctx); err == nil {
		t.Fatal("a renewal for another user kept the socket open")
	}
}
