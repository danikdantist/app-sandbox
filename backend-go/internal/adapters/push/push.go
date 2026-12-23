// Package push delivers the domain events of the chat, notify, room and wscommon modules through ws-common.
// It picks the event names and the protobuf payloads; the modules see only domain values and the ports they declare.
package push

import (
	"context"

	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/types/known/timestamppb"

	notifyv1 "dim/app-sandbox-backend/gen/sandbox/notify/v1"
	wscommonv1 "dim/app-sandbox-backend/gen/sandbox/wscommon/v1"
	"dim/app-sandbox-backend/internal/adapters/chatwire"
	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/modules/notify"
	"dim/app-sandbox-backend/internal/modules/room"
	"dim/app-sandbox-backend/internal/modules/wscommon"
	"dim/app-sandbox-backend/internal/platform/auth"
)

// Transport is the part of the ws-common client that the adapter uses. The dim/ws client satisfies it.
type Transport interface {
	SendToUser(ctx context.Context, userID, eventName string, msg proto.Message) (bool, error)
	PublishToTopic(ctx context.Context, topic, eventName string, msg proto.Message) (bool, error)
	Broadcast(ctx context.Context, userIDs []string, eventName string, msg proto.Message) (uint32, error)
}

// Pusher implements the ports of the modules on top of a ws-common transport.
type Pusher struct {
	transport Transport
}

// New wraps a ws-common transport.
func New(transport Transport) *Pusher {
	return &Pusher{transport: transport}
}

// PublishLine sends a stored line to the room's private topic.
func (p *Pusher) PublishLine(ctx context.Context, r chat.Room, msg chat.Message) (bool, error) {
	return p.transport.PublishToTopic(ctx, r.PrivateTopic(), chat.EventName, chatwire.Message(msg))
}

// NotifyDM sends a DM notice to the recipient's user channel.
func (p *Pusher) NotifyDM(ctx context.Context, userID auth.UserID, notice chat.DMNotice) (bool, error) {
	return p.transport.SendToUser(ctx, string(userID), chat.UserEventDM, chatwire.DMNotice(notice))
}

// SendToast sends a toast to the user's tabs.
func (p *Pusher) SendToast(ctx context.Context, userID auth.UserID, toast notify.Toast) (bool, error) {
	return p.transport.SendToUser(ctx, string(userID), notify.EventName, &notifyv1.Toast{
		Text:   toast.Text,
		SentAt: timestamppb.New(toast.SentAt),
	})
}

// PublishNotice sends a demo notice to a topic.
func (p *Pusher) PublishNotice(ctx context.Context, topic string, notice room.Notice) (bool, error) {
	return p.transport.PublishToTopic(ctx, topic, room.EventName, &notifyv1.Toast{
		Text:   notice.Text,
		SentAt: timestamppb.New(notice.SentAt),
	})
}

// SendEcho sends an echo to one user.
func (p *Pusher) SendEcho(ctx context.Context, userID auth.UserID, echo wscommon.Echo) (bool, error) {
	return p.transport.SendToUser(ctx, string(userID), wscommon.EventName, echoEvent(echo))
}

// BroadcastEcho sends an echo to several users.
func (p *Pusher) BroadcastEcho(ctx context.Context, userIDs []auth.UserID, echo wscommon.Echo) (uint32, error) {
	recipients := make([]string, 0, len(userIDs))
	for _, id := range userIDs {
		recipients = append(recipients, string(id))
	}
	return p.transport.Broadcast(ctx, recipients, wscommon.EventName, echoEvent(echo))
}

func echoEvent(echo wscommon.Echo) *wscommonv1.EchoEvent {
	return &wscommonv1.EchoEvent{
		Text:   echo.Text,
		Via:    echo.Via,
		SentAt: timestamppb.New(echo.SentAt),
	}
}
