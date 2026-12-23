package chat

import (
	"strings"

	"dim/app-sandbox-backend/internal/topics"
)

// EventName is the event browsers listen for on a conversation topic.
const EventName = "message"

// UserEventDM is the personal-user event for a new DM line (toast / sidebar).
const UserEventDM = "chat_dm"

// PrivateTopic is the ws-common private channel of the room.
func (r Room) PrivateTopic() string {
	return r.topic("private")
}

// PresenceTopic is the ws-common presence channel of the room.
func (r Room) PresenceTopic() string {
	return r.topic("presence")
}

// topic builds a ws-common topic of the given class for this room.
func (r Room) topic(class string) string {
	if r.IsDM() {
		return topics.Prefix(class) + "dm:" + r.pairKey
	}
	return topics.Prefix(class) + "chat:" + string(r.id)
}

// Topic is a ws-common topic that names a conversation the caller may ask a ticket for. Only ParseTopic makes one.
type Topic struct {
	raw     string
	kind    RoomKind
	roomID  RoomID // set for open rooms
	pairKey string // set for DMs
}

// ParseTopic maps a wire topic to the conversation it names. A topic that names no conversation, or names a
// room by something other than a uuid, is ErrForbiddenTopic.
func ParseTopic(raw string) (Topic, error) {
	for _, class := range []string{"private", "presence"} {
		if rest, found := strings.CutPrefix(raw, topics.Prefix(class)+"chat:"); found {
			id, err := ParseRoomID(rest)
			if err != nil {
				return Topic{}, ErrForbiddenTopic
			}
			return Topic{raw: raw, kind: KindRoom, roomID: id}, nil
		}
		if rest, found := strings.CutPrefix(raw, topics.Prefix(class)+"dm:"); found {
			if rest == "" || strings.Contains(rest, ":") {
				return Topic{}, ErrForbiddenTopic
			}
			return Topic{raw: raw, kind: KindDM, pairKey: rest}, nil
		}
	}
	return Topic{}, ErrForbiddenTopic
}

// String returns the topic exactly as the client sent it. The ticket is bound to this string.
func (t Topic) String() string {
	return t.raw
}
