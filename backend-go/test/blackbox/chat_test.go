package blackbox_test

import (
	"context"
	"fmt"
	"net/http"
	"strings"
	"testing"
	"time"

	"connectrpc.com/connect"
	"github.com/google/uuid"

	chatv1 "dim/app-sandbox-backend/gen/sandbox/chat/v1"
	"dim/app-sandbox-backend/gen/sandbox/chat/v1/chatv1connect"
	"dim/app-sandbox-backend/internal/adapters/push"
	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/server"
	"dim/app-sandbox-backend/test/support"
	"dim/ws"
	"dim/ws/envelope"
	"dim/ws/ticket"
)

func chatAPI(t *testing.T, sso *support.SSO, pushURL string, store chat.Store) http.Handler {
	t.Helper()
	issuer := ticket.NewIssuer("app-sandbox", []byte("chat-secret"), time.Minute)
	pusher := push.New(ws.NewClient(pushURL, "app-sandbox"))
	module, err := chat.New(chat.Deps{
		Store:     store,
		Issuer:    issuer,
		Publisher: pusher,
		Notifier:  pusher,
		Now:       func() time.Time { return support.FixedNow },
	})
	if err != nil {
		t.Fatal(err)
	}
	return server.New(server.Options{
		Authenticator: support.NewAuthenticator(t, sso),
		Chat:          module,
	})
}

func chatClient(handler http.Handler) chatv1connect.ChatClient {
	return chatv1connect.NewChatClient(support.HandlerClient(handler), support.APIBase)
}

func TestChatCreateRoomSendAndHistory(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	token := sso.Token(t, "k1", signer, "user-1")
	createReq := connect.NewRequest(&chatv1.CreateRoomRequest{Title: "Lobby"})
	createReq.Header().Set("Authorization", "Bearer "+token)
	created, err := client.CreateRoom(context.Background(), createReq)
	if err != nil {
		t.Fatal(err)
	}
	room := created.Msg.GetRoom()
	if room.GetTitle() != "Lobby" || room.GetPrivateTopic() == "" {
		t.Fatalf("room = %+v", room)
	}

	setNickname(t, client, token, "Alice")

	sendReq := connect.NewRequest(&chatv1.SendMessageRequest{
		RoomId: room.GetId(),
		Body:   "hello room",
	})
	sendReq.Header().Set("Authorization", "Bearer "+token)
	sent, err := client.SendMessage(context.Background(), sendReq)
	if err != nil {
		t.Fatal(err)
	}
	if sent.Msg.GetMessage().GetBody() != "hello room" || !sent.Msg.GetDelivered() {
		t.Fatalf("sent = %+v", sent.Msg)
	}

	pubs := push.Publishes()
	if len(pubs) != 1 {
		t.Fatalf("publishes = %d", len(pubs))
	}
	if pubs[0].GetTopic() != room.GetPrivateTopic() || pubs[0].GetEventType() != "message" {
		t.Fatalf("publish = topic %q event %q", pubs[0].GetTopic(), pubs[0].GetEventType())
	}
	msg, err := envelope.Unpack[*chatv1.ChatMessage](pubs[0].GetEnvelope())
	if err != nil {
		t.Fatal(err)
	}
	if msg.GetBody() != "hello room" || msg.GetAuthorId() == "" {
		t.Fatalf("envelope = %+v", msg)
	}

	listReq := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: room.GetId(), Limit: 50})
	listReq.Header().Set("Authorization", "Bearer "+token)
	listed, err := client.ListMessages(context.Background(), listReq)
	if err != nil {
		t.Fatal(err)
	}
	if len(listed.Msg.GetMessages()) != 1 || listed.Msg.GetMessages()[0].GetBody() != "hello room" {
		t.Fatalf("history = %+v", listed.Msg.GetMessages())
	}
}

func TestChatDmTicketDeniedForStranger(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	alice := sso.Token(t, "k1", signer, "alice")
	bob := sso.Token(t, "k1", signer, "bob")
	carol := sso.Token(t, "k1", signer, "carol")

	openReq := connect.NewRequest(&chatv1.OpenDmRequest{OtherUserId: "bob"})
	openReq.Header().Set("Authorization", "Bearer "+alice)
	opened, err := client.OpenDm(context.Background(), openReq)
	if err != nil {
		t.Fatal(err)
	}
	dm := opened.Msg.GetDm()
	if dm.GetOtherUserId() != "bob" {
		t.Fatalf("other = %q", dm.GetOtherUserId())
	}

	okReq := connect.NewRequest(&chatv1.AuthorizeTopicRequest{Topic: dm.GetPrivateTopic(), SessionId: "s-bob"})
	okReq.Header().Set("Authorization", "Bearer "+bob)
	if _, err := client.AuthorizeTopic(context.Background(), okReq); err != nil {
		t.Fatalf("bob should get a ticket: %v", err)
	}

	denyReq := connect.NewRequest(&chatv1.AuthorizeTopicRequest{Topic: dm.GetPrivateTopic(), SessionId: "s-carol"})
	denyReq.Header().Set("Authorization", "Bearer "+carol)
	_, err = client.AuthorizeTopic(context.Background(), denyReq)
	if connect.CodeOf(err) != connect.CodePermissionDenied {
		t.Fatalf("code = %v, want permission_denied; err %v", connect.CodeOf(err), err)
	}

	listReq := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: dm.GetId()})
	listReq.Header().Set("Authorization", "Bearer "+carol)
	_, err = client.ListMessages(context.Background(), listReq)
	if connect.CodeOf(err) != connect.CodePermissionDenied {
		t.Fatalf("list code = %v, want permission_denied; err %v", connect.CodeOf(err), err)
	}
}

func TestChatDmSendNotifiesTheOtherUser(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	alice := sso.Token(t, "k1", signer, "alice")

	openReq := connect.NewRequest(&chatv1.OpenDmRequest{OtherUserId: "bob"})
	openReq.Header().Set("Authorization", "Bearer "+alice)
	opened, err := client.OpenDm(context.Background(), openReq)
	if err != nil {
		t.Fatal(err)
	}
	dm := opened.Msg.GetDm()

	setNickname(t, client, alice, "Alice")

	sendReq := connect.NewRequest(&chatv1.SendMessageRequest{
		RoomId: dm.GetId(),
		Body:   "привет, боб",
	})
	sendReq.Header().Set("Authorization", "Bearer "+alice)
	if _, err := client.SendMessage(context.Background(), sendReq); err != nil {
		t.Fatal(err)
	}

	users := push.UserPushes()
	if len(users) != 1 {
		t.Fatalf("SendToUser count = %d, want 1", len(users))
	}
	if users[0].GetUserId() != "bob" || users[0].GetEventType() != chat.UserEventDM {
		t.Fatalf("push = user %q event %q", users[0].GetUserId(), users[0].GetEventType())
	}
	notice, err := envelope.Unpack[*chatv1.DmNotice](users[0].GetEnvelope())
	if err != nil {
		t.Fatal(err)
	}
	if notice.GetRoomId() != dm.GetId() || notice.GetFromUserId() != "alice" || notice.GetPreview() != "привет, боб" || notice.GetDisplayName() != "Alice" {
		t.Fatalf("notice = %+v", notice)
	}
}

// setNickname stores the nickname of the caller behind token and fails the test on error.
func setNickname(t *testing.T, client chatv1connect.ChatClient, token, nickname string) *chatv1.Profile {
	t.Helper()
	req := connect.NewRequest(&chatv1.SetNicknameRequest{Nickname: nickname})
	req.Header().Set("Authorization", "Bearer "+token)
	resp, err := client.SetNickname(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	return resp.Msg.GetProfile()
}

func TestChatSendNeedsANickname(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	token := sso.Token(t, "k1", signer, "alice")
	createReq := connect.NewRequest(&chatv1.CreateRoomRequest{Title: "Lobby"})
	createReq.Header().Set("Authorization", "Bearer "+token)
	created, err := client.CreateRoom(context.Background(), createReq)
	if err != nil {
		t.Fatal(err)
	}
	roomID := created.Msg.GetRoom().GetId()

	profileReq := connect.NewRequest(&chatv1.GetProfileRequest{})
	profileReq.Header().Set("Authorization", "Bearer "+token)
	profile, err := client.GetProfile(context.Background(), profileReq)
	if err != nil {
		t.Fatal(err)
	}
	if profile.Msg.GetProfile().GetNickname() != "" || profile.Msg.GetProfile().GetUserId() != "alice" {
		t.Fatalf("profile = %+v, want empty nickname for alice", profile.Msg.GetProfile())
	}

	sendReq := connect.NewRequest(&chatv1.SendMessageRequest{RoomId: roomID, Body: "hi"})
	sendReq.Header().Set("Authorization", "Bearer "+token)
	_, err = client.SendMessage(context.Background(), sendReq)
	if connect.CodeOf(err) != connect.CodeFailedPrecondition {
		t.Fatalf("code = %v, want failed_precondition; err %v", connect.CodeOf(err), err)
	}
	if len(push.Publishes()) != 0 {
		t.Fatalf("publishes = %d, want 0 without a nickname", len(push.Publishes()))
	}

	listReq := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: roomID})
	listReq.Header().Set("Authorization", "Bearer "+token)
	listed, err := client.ListMessages(context.Background(), listReq)
	if err != nil {
		t.Fatal(err)
	}
	if len(listed.Msg.GetMessages()) != 0 {
		t.Fatalf("history = %+v, want nothing stored", listed.Msg.GetMessages())
	}
}

func TestChatNicknameBelongsToItsOwner(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	alice := sso.Token(t, "k1", signer, "alice")
	bob := sso.Token(t, "k1", signer, "bob")

	setNickname(t, client, alice, "Alice")
	if got := setNickname(t, client, bob, "  Bobby  ").GetNickname(); got != "Bobby" {
		t.Fatalf("trimmed nickname = %q, want Bobby", got)
	}

	createReq := connect.NewRequest(&chatv1.CreateRoomRequest{Title: "Lobby"})
	createReq.Header().Set("Authorization", "Bearer "+alice)
	created, err := client.CreateRoom(context.Background(), createReq)
	if err != nil {
		t.Fatal(err)
	}
	roomID := created.Msg.GetRoom().GetId()

	// Rooms are open to every signed-in user, so Bob may post. Each stored line carries the nickname
	// that was current when it was written.
	sendReq := connect.NewRequest(&chatv1.SendMessageRequest{RoomId: roomID, Body: "from bob"})
	sendReq.Header().Set("Authorization", "Bearer "+bob)
	if _, err := client.SendMessage(context.Background(), sendReq); err != nil {
		t.Fatal(err)
	}
	setNickname(t, client, bob, "Robert")

	sendReq = connect.NewRequest(&chatv1.SendMessageRequest{RoomId: roomID, Body: "again"})
	sendReq.Header().Set("Authorization", "Bearer "+bob)
	if _, err := client.SendMessage(context.Background(), sendReq); err != nil {
		t.Fatal(err)
	}

	pubs := push.Publishes()
	if len(pubs) != 2 {
		t.Fatalf("publishes = %d, want 2", len(pubs))
	}
	first, err := envelope.Unpack[*chatv1.ChatMessage](pubs[0].GetEnvelope())
	if err != nil {
		t.Fatal(err)
	}
	second, err := envelope.Unpack[*chatv1.ChatMessage](pubs[1].GetEnvelope())
	if err != nil {
		t.Fatal(err)
	}
	if first.GetAuthorId() != "bob" || second.GetAuthorId() != "bob" {
		t.Fatalf("author ids = %q, %q; want bob", first.GetAuthorId(), second.GetAuthorId())
	}

	// The name is not copied onto the lines: after a rename everyone sees the current nickname.
	names := profilesOf(t, client, alice, []string{"bob"})
	if names["bob"] != "Robert" {
		t.Fatalf("bob nickname = %q, want Robert after the rename", names["bob"])
	}

	aliceProfileReq := connect.NewRequest(&chatv1.GetProfileRequest{})
	aliceProfileReq.Header().Set("Authorization", "Bearer "+alice)
	profile, err := client.GetProfile(context.Background(), aliceProfileReq)
	if err != nil {
		t.Fatal(err)
	}
	if profile.Msg.GetProfile().GetNickname() != "Alice" {
		t.Fatalf("alice nickname = %q, want Alice", profile.Msg.GetProfile().GetNickname())
	}
}

// profilesOf asks GetProfiles for userIDs as the caller behind token and returns nickname by user id.
func profilesOf(t *testing.T, client chatv1connect.ChatClient, token string, userIDs []string) map[string]string {
	t.Helper()
	req := connect.NewRequest(&chatv1.GetProfilesRequest{UserIds: userIDs})
	req.Header().Set("Authorization", "Bearer "+token)
	resp, err := client.GetProfiles(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	out := make(map[string]string, len(resp.Msg.GetProfiles()))
	for _, p := range resp.Msg.GetProfiles() {
		out[p.GetUserId()] = p.GetNickname()
	}
	return out
}

func TestChatGetProfilesReturnsNicknamesInAskedOrder(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))

	alice := sso.Token(t, "k1", signer, "alice")
	setNickname(t, client, alice, "Alice")

	// bob has no nickname: he is returned with an empty one. Blanks and repeats are dropped.
	req := connect.NewRequest(&chatv1.GetProfilesRequest{UserIds: []string{"bob", " alice ", "", "bob", "alice"}})
	req.Header().Set("Authorization", "Bearer "+alice)
	resp, err := client.GetProfiles(context.Background(), req)
	if err != nil {
		t.Fatal(err)
	}
	got := resp.Msg.GetProfiles()
	if len(got) != 2 || got[0].GetUserId() != "bob" || got[0].GetNickname() != "" || got[1].GetUserId() != "alice" || got[1].GetNickname() != "Alice" {
		t.Fatalf("profiles = %+v, want bob with no nickname then alice", got)
	}
}

func TestChatGetProfilesLimitsTheLookup(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))
	token := sso.Token(t, "k1", signer, "user-1")

	ids := make([]string, 101)
	for i := range ids {
		ids[i] = fmt.Sprintf("user-%03d", i)
	}
	req := connect.NewRequest(&chatv1.GetProfilesRequest{UserIds: ids})
	req.Header().Set("Authorization", "Bearer "+token)
	_, err := client.GetProfiles(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument for 101 ids; err %v", connect.CodeOf(err), err)
	}
}

func TestChatGetProfilesNeedsAToken(t *testing.T) {
	sso := support.NewSSO(t)
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))

	_, err := client.GetProfiles(context.Background(), connect.NewRequest(&chatv1.GetProfilesRequest{UserIds: []string{"alice"}}))
	if connect.CodeOf(err) != connect.CodeUnauthenticated {
		t.Fatalf("code = %v, want unauthenticated; err %v", connect.CodeOf(err), err)
	}
}

func TestChatNicknameValidation(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))

	token := sso.Token(t, "k1", signer, "user-1")
	for name, raw := range map[string]string{
		"empty":        "   ",
		"too long":     strings.Repeat("я", 33),
		"control char": "bad\nname",
		"markup":       "<b>x</b>",
	} {
		req := connect.NewRequest(&chatv1.SetNicknameRequest{Nickname: raw})
		req.Header().Set("Authorization", "Bearer "+token)
		_, err := client.SetNickname(context.Background(), req)
		if connect.CodeOf(err) != connect.CodeInvalidArgument {
			t.Fatalf("%s: code = %v, want invalid_argument; err %v", name, connect.CodeOf(err), err)
		}
	}
}

func TestChatPublishFailureDoesNotDuplicateTheLine(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	store := chat.NewMemoryStore()
	client := chatClient(chatAPI(t, sso, push.URL, store))

	token := sso.Token(t, "k1", signer, "user-1")
	createReq := connect.NewRequest(&chatv1.CreateRoomRequest{Title: "Lobby"})
	createReq.Header().Set("Authorization", "Bearer "+token)
	created, err := client.CreateRoom(context.Background(), createReq)
	if err != nil {
		t.Fatal(err)
	}
	roomID := created.Msg.GetRoom().GetId()
	setNickname(t, client, token, "Alice")

	push.SetFailPublish(true)
	sendReq := connect.NewRequest(&chatv1.SendMessageRequest{RoomId: roomID, Body: "stored once"})
	sendReq.Header().Set("Authorization", "Bearer "+token)
	sent, err := client.SendMessage(context.Background(), sendReq)
	if err != nil {
		t.Fatalf("send must succeed when the line is stored: %v", err)
	}
	if sent.Msg.GetDelivered() {
		t.Fatal("delivered = true while ws-common is down")
	}
	if sent.Msg.GetMessage().GetId() == "" || sent.Msg.GetMessage().GetBody() != "stored once" {
		t.Fatalf("message = %+v", sent.Msg.GetMessage())
	}

	listReq := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: roomID, Limit: 50})
	listReq.Header().Set("Authorization", "Bearer "+token)
	listed, err := client.ListMessages(context.Background(), listReq)
	if err != nil {
		t.Fatal(err)
	}
	if len(listed.Msg.GetMessages()) != 1 || listed.Msg.GetMessages()[0].GetId() != sent.Msg.GetMessage().GetId() {
		t.Fatalf("history = %+v, want exactly the stored line", listed.Msg.GetMessages())
	}
}

// TestChatRefusesAnEmptySession: a conversation ticket is never bound to an empty session id.
func TestChatRefusesAnEmptySession(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))
	token := sso.Token(t, "k1", signer, "alice")

	createReq := connect.NewRequest(&chatv1.CreateRoomRequest{Title: "Lobby"})
	createReq.Header().Set("Authorization", "Bearer "+token)
	created, err := client.CreateRoom(context.Background(), createReq)
	if err != nil {
		t.Fatal(err)
	}

	req := connect.NewRequest(&chatv1.AuthorizeTopicRequest{Topic: created.Msg.GetRoom().GetPrivateTopic(), SessionId: ""})
	req.Header().Set("Authorization", "Bearer "+token)
	_, err = client.AuthorizeTopic(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument; err %v", connect.CodeOf(err), err)
	}
}

// TestChatMalformedRoomIDIsInvalidArgument: a room id that is not a uuid is bad input, whichever store is used.
func TestChatMalformedRoomIDIsInvalidArgument(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))

	req := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: "not-a-uuid"})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "alice"))
	_, err := client.ListMessages(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument; err %v", connect.CodeOf(err), err)
	}
}

// TestChatMalformedBeforeIDIsInvalidArgument: a cursor that is not a message id is bad input, not a database error.
func TestChatMalformedBeforeIDIsInvalidArgument(t *testing.T) {
	sso := support.NewSSO(t)
	signer := sso.Publish(t, "k1")
	push := support.NewFakePush(t, true)
	client := chatClient(chatAPI(t, sso, push.URL, chat.NewMemoryStore()))

	req := connect.NewRequest(&chatv1.ListMessagesRequest{RoomId: uuid.NewString(), BeforeId: "not-a-uuid"})
	req.Header().Set("Authorization", "Bearer "+sso.Token(t, "k1", signer, "alice"))
	_, err := client.ListMessages(context.Background(), req)
	if connect.CodeOf(err) != connect.CodeInvalidArgument {
		t.Fatalf("code = %v, want invalid_argument; err %v", connect.CodeOf(err), err)
	}
}
