// Package chatwire maps chat domain values to the protobuf messages of sandbox.chat.v1. It is the only code that
// knows those field names: the chat module works with domain values, and the push and HTTP adapters call here.
package chatwire

import (
	"google.golang.org/protobuf/types/known/timestamppb"

	chatv1 "dim/app-sandbox-backend/gen/sandbox/chat/v1"
	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/auth"
)

// Profile maps a chat profile to the wire type.
func Profile(p chat.Profile) *chatv1.Profile {
	return &chatv1.Profile{UserId: p.UserID().String(), Nickname: string(p.Nickname())}
}

// Conversation maps a room to the wire type as seen by viewerID.
func Conversation(r chat.Room, viewerID auth.UserID) *chatv1.Conversation {
	c := &chatv1.Conversation{
		Id:            string(r.ID()),
		PrivateTopic:  r.PrivateTopic(),
		PresenceTopic: r.PresenceTopic(),
	}
	if r.IsDM() {
		c.Kind = chatv1.RoomKind_ROOM_KIND_DM
		if other, ok := r.OtherMember(viewerID); ok {
			c.OtherUserId = other.String()
		}
		return c
	}
	c.Kind = chatv1.RoomKind_ROOM_KIND_ROOM
	c.Title = string(r.Title())
	return c
}

// Message maps one stored line to the wire type. It names the author by id only.
func Message(m chat.Message) *chatv1.ChatMessage {
	return &chatv1.ChatMessage{
		Id:       string(m.ID()),
		RoomId:   string(m.RoomID()),
		AuthorId: m.AuthorID().String(),
		Body:     string(m.Body()),
		SentAt:   timestamppb.New(m.CreatedAt()),
	}
}

// DMNotice maps a DM notice to the wire type of the user event.
func DMNotice(n chat.DMNotice) *chatv1.DmNotice {
	return &chatv1.DmNotice{
		RoomId:      string(n.RoomID),
		FromUserId:  n.FromUserID.String(),
		DisplayName: string(n.DisplayName),
		Preview:     n.Preview,
		SentAt:      timestamppb.New(n.SentAt),
	}
}
