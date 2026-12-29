package blackbox_test

import (
	"bufio"
	"context"
	"crypto/sha256"
	"crypto/tls"
	"encoding/binary"
	"errors"
	"io"
	"net"
	"net/http/httptest"
	"testing"
	"time"

	"connectrpc.com/connect"
	"github.com/quic-go/quic-go"
	"github.com/quic-go/webtransport-go"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/types/known/anypb"

	drawv1 "dim/app-sandbox-backend/gen/sandbox/draw/v1"
	fastadapter "dim/app-sandbox-backend/internal/adapters/fast"
	"dim/app-sandbox-backend/internal/api"
	"dim/app-sandbox-backend/internal/modules/draw"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/fast"
	"dim/fast/devcert"
	fastv1 "dim/fast/gen/dim/fast/v1"
	"dim/fast/gen/dim/fast/v1/fastv1connect"
)

// startDrawWT runs the sandbox the way cmd/sandbox does: the fast server gets the dev certificate and its hashes,
// WebTransport listens on its own UDP socket at /draw/wt, and the HTTP API publishes both addresses in GetEndpoints.
func startDrawWT(t *testing.T) (fastv1connect.FastServiceClient, func(subject string) string) {
	t.Helper()
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	verifier := support.NewVerifier(t, sso)

	pc, err := net.ListenPacket("udp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	certs, err := devcert.New(0, "127.0.0.1", "localhost")
	if err != nil {
		t.Fatal(err)
	}
	cfg := fast.Config{
		PublicWebSocketURL:    "wss://sandbox.test/api/draw/ws",
		PublicWebTransportURL: "https://" + pc.LocalAddr().String() + "/draw/wt",
	}.WithDefaults()
	board := draw.New(draw.NewRoom(draw.SnapshotBudget(cfg.MaxOutboundReliable)))
	fastServer, err := fast.NewServer(cfg, fast.Options{
		Authenticator:     api.FastAuthenticator{Verifier: verifier},
		OnConnect:         fastadapter.ServeDraw(board),
		CertificateHashes: certs.Hashes,
	})
	if err != nil {
		t.Fatal(err)
	}

	ctx, cancel := context.WithCancel(context.Background())
	wtDone := make(chan error, 1)
	go func() { wtDone <- fastServer.ServeWebTransportConn(ctx, pc, certs.TLSConfig(), "/draw/wt") }()
	t.Cleanup(func() {
		cancel()
		// The server stops on cancel; its return value only explains the stop in the test log.
		t.Logf("webtransport stopped: %v", <-wtDone)
		_ = fastServer.Close()
	})

	srv := httptest.NewServer(server.New(server.Options{Authenticator: api.NewBearerAuthenticator(verifier), Fast: fastServer}))
	t.Cleanup(srv.Close)

	token := func(subject string) string {
		return sso.Token(t, "k1", signer, subject)
	}
	return fastv1connect.NewFastServiceClient(srv.Client(), srv.URL+"/api"), token
}

// endpoints asks GetEndpoints the way the page does, with the token of the signed-in user.
func endpoints(t *testing.T, client fastv1connect.FastServiceClient, token string) *fastv1.GetEndpointsResponse {
	t.Helper()
	req := connect.NewRequest(&fastv1.GetEndpointsRequest{})
	req.Header().Set("Authorization", "Bearer "+token)
	res, err := client.GetEndpoints(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	return res.Msg
}

// wtBoard is a browser over WebTransport: datagrams for the fast lane, one uni stream each way for the reliable lane.
type wtBoard struct {
	t    *testing.T
	sess *webtransport.Session
	out  *webtransport.SendStream
	rel  chan []byte
	fast chan []byte
}

// dialWTBoard checks the server certificate against the hashes from GetEndpoints, as Chrome does with
// serverCertificateHashes. Any other hash makes the dial fail.
func dialWTBoard(t *testing.T, url string, hashes [][]byte) (*wtBoard, error) {
	t.Helper()
	tr := &webtransport.Transport{
		TLSClientConfig: &tls.Config{
			InsecureSkipVerify: true, // the check is VerifyConnection below, not the CA chain
			VerifyConnection: func(state tls.ConnectionState) error {
				sum := sha256.Sum256(state.PeerCertificates[0].Raw)
				for _, h := range hashes {
					if string(h) == string(sum[:]) {
						return nil
					}
				}
				return errors.New("certificate hash is not in the published list")
			},
		},
		QUICConfig: &quic.Config{EnableDatagrams: true, EnableStreamResetPartialDelivery: true},
	}
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	_, sess, err := tr.Dial(ctx, url, nil)
	if err != nil {
		return nil, err
	}
	b := &wtBoard{t: t, sess: sess, rel: make(chan []byte, 256), fast: make(chan []byte, 256)}
	t.Cleanup(func() { _ = sess.CloseWithError(0, "") })

	go func() {
		str, err := sess.AcceptUniStream(context.Background())
		if err != nil {
			return
		}
		br := bufio.NewReader(str)
		for {
			n, err := binary.ReadUvarint(br)
			if err != nil {
				return
			}
			body := make([]byte, n)
			if _, err := io.ReadFull(br, body); err != nil {
				return
			}
			b.rel <- body
		}
	}()
	go func() {
		for {
			d, err := sess.ReceiveDatagram(context.Background())
			if err != nil {
				return
			}
			b.fast <- d
		}
	}()
	return b, nil
}

func (b *wtBoard) writeReliable(msg []byte) {
	b.t.Helper()
	if b.out == nil {
		str, err := b.sess.OpenUniStreamSync(context.Background())
		if err != nil {
			b.t.Fatal(err)
		}
		b.out = str
	}
	if _, err := b.out.Write(append(binary.AppendUvarint(nil, uint64(len(msg))), msg...)); err != nil {
		b.t.Fatal(err)
	}
}

func (b *wtBoard) readReliable() []byte {
	b.t.Helper()
	select {
	case m := <-b.rel:
		return m
	case <-time.After(5 * time.Second):
		b.t.Fatal("no reliable message")
	}
	return nil
}

func (b *wtBoard) readFast() []byte {
	b.t.Helper()
	select {
	case d := <-b.fast:
		return d
	case <-time.After(5 * time.Second):
		b.t.Fatal("no fast datagram")
	}
	return nil
}

func (b *wtBoard) sendFast(payload []byte) {
	b.t.Helper()
	if err := b.sess.SendDatagram(payload); err != nil {
		b.t.Fatal(err)
	}
}

func (b *wtBoard) auth(token string) *fastv1.AuthResponse {
	b.t.Helper()
	raw, err := proto.Marshal(&fastv1.AuthRequest{ProtocolVersion: fast.ProtocolVersion, Credentials: []byte(token)})
	if err != nil {
		b.t.Fatal(err)
	}
	b.writeReliable(raw)
	var res fastv1.AuthResponse
	if err := proto.Unmarshal(b.readReliable(), &res); err != nil {
		b.t.Fatal(err)
	}
	return &res
}

func (b *wtBoard) command(requestID uint32, cmd proto.Message) {
	b.t.Helper()
	payload, err := anypb.New(cmd)
	if err != nil {
		b.t.Fatal(err)
	}
	raw, err := proto.Marshal(&fastv1.Envelope{RequestId: requestID, Payload: payload})
	if err != nil {
		b.t.Fatal(err)
	}
	b.writeReliable(raw)
}

func (b *wtBoard) event() *fastv1.Envelope {
	b.t.Helper()
	var env fastv1.Envelope
	if err := proto.Unmarshal(b.readReliable(), &env); err != nil {
		b.t.Fatal(err)
	}
	return &env
}

// joinWT connects, signs in and joins the board, the same steps the page takes.
func joinWT(t *testing.T, client fastv1connect.FastServiceClient, token string) (*wtBoard, *drawv1.SnapshotEvt) {
	t.Helper()
	ep := endpoints(t, client, token)
	b, err := dialWTBoard(t, ep.WebtransportUrl, ep.DevCertSha256)
	if err != nil {
		t.Fatal(err)
	}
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

func TestWebTransportRefusesACertificateNotPublished(t *testing.T) {
	client, token := startDrawWT(t)
	ep := endpoints(t, client, token("alice"))
	if len(ep.DevCertSha256) == 0 {
		t.Fatal("no certificate hash published in dev")
	}
	if _, err := dialWTBoard(t, ep.WebtransportUrl, [][]byte{make([]byte, 32)}); err == nil {
		t.Fatal("dial succeeded with a hash that was not published")
	}
}

func TestTwoPlayersDrawOverWebTransport(t *testing.T) {
	client, token := startDrawWT(t)

	ep := endpoints(t, client, token("alice"))
	if ep.WebtransportUrl == "" {
		t.Fatal("WebTransport is not published")
	}

	alice, snapA := joinWT(t, client, token("alice"))
	if snapA.Online != 1 || len(snapA.Strokes) != 0 {
		t.Fatalf("first snapshot %v", snapA)
	}
	bob, snapB := joinWT(t, client, token("bob"))
	if snapB.Online != 2 || snapB.PlayerId == snapA.PlayerId {
		t.Fatalf("second snapshot %v", snapB)
	}
	var online drawv1.OnlineEvt
	if env := alice.event(); env.Payload.UnmarshalTo(&online) != nil || online.Count != 2 {
		t.Fatalf("alice was not told bob joined: %v", env)
	}

	// A draft is a datagram: the other player gets it with the player id in front, the sender gets nothing back.
	draft := packStroke(1, false, 1, 1, 6, [2]int{10, 10}, [2]int{14, 12})
	alice.sendFast(draft)
	got := bob.readFast()
	if uint32(got[0])|uint32(got[1])<<8 != snapA.PlayerId || string(got[2:]) != string(draft) {
		t.Fatalf("draft relay %v", got)
	}

	// A finished stroke is a request on the reliable lane: alice gets the answer, bob the event.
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

	// A refused command keeps the connection: a command before the join is answered with not_joined.
	daveEndpoints := endpoints(t, client, token("dave"))
	stranger, err := dialWTBoard(t, daveEndpoints.WebtransportUrl, daveEndpoints.DevCertSha256)
	if err != nil {
		t.Fatal(err)
	}
	if res := stranger.auth(token("dave")); res.Status != fastv1.AuthStatus_AUTH_STATUS_OK {
		t.Fatalf("dave auth %v", res.Status)
	}
	stranger.command(9, &drawv1.CommitStrokeCmd{Stroke: final})
	var rej fastv1.RejectedEvt
	refused := stranger.event()
	if refused.InReplyTo != 9 || refused.Payload.UnmarshalTo(&rej) != nil || rej.Code != "not_joined" {
		t.Fatalf("refusal %v", refused)
	}

	// A late player gets the whole board in the snapshot, over the same transport.
	_, snapLate := joinWT(t, client, token("erin"))
	if len(snapLate.Strokes) != 1 || string(snapLate.Strokes[0]) != string(final) {
		t.Fatalf("late snapshot %v", snapLate)
	}
}
