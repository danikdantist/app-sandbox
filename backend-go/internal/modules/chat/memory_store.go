package chat

import (
	"context"
	"sort"
	"sync"
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// MemoryStore is an in-process Store for blackbox tests.
type MemoryStore struct {
	mu        sync.Mutex
	rooms     map[RoomID]Room
	byPair    map[string]RoomID // pair_key → room id
	messages  map[RoomID][]Message
	nicknames map[auth.UserID]Nickname
}

// NewMemoryStore returns an empty store.
func NewMemoryStore() *MemoryStore {
	return &MemoryStore{
		rooms:     map[RoomID]Room{},
		byPair:    map[string]RoomID{},
		messages:  map[RoomID][]Message{},
		nicknames: map[auth.UserID]Nickname{},
	}
}

func (s *MemoryStore) ListRooms(context.Context) ([]Room, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Room, 0)
	for _, r := range s.rooms {
		if r.Admits(KindRoom) {
			out = append(out, r)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].CreatedAt().Before(out[j].CreatedAt()) })
	return out, nil
}

func (s *MemoryStore) CreateRoom(_ context.Context, room Room) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.rooms[room.ID()] = room
	return nil
}

func (s *MemoryStore) ListDMs(_ context.Context, userID auth.UserID) ([]Room, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Room, 0)
	for _, r := range s.rooms {
		if r.IsDM() && r.OpenTo(userID) {
			out = append(out, r)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].CreatedAt().Before(out[j].CreatedAt()) })
	return out, nil
}

func (s *MemoryStore) FindDMByPair(_ context.Context, pairKey string) (Room, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	id, ok := s.byPair[pairKey]
	if !ok {
		return Room{}, ErrNotFound
	}
	return s.rooms[id], nil
}

func (s *MemoryStore) CreateDM(_ context.Context, room Room) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.rooms[room.ID()] = room
	s.byPair[room.PairKey()] = room.ID()
	return nil
}

func (s *MemoryStore) GetRoom(_ context.Context, id RoomID) (Room, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	r, ok := s.rooms[id]
	if !ok {
		return Room{}, ErrNotFound
	}
	return r, nil
}

func (s *MemoryStore) InsertMessage(_ context.Context, msg Message) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.messages[msg.RoomID()] = append(s.messages[msg.RoomID()], msg)
	return nil
}

func (s *MemoryStore) ListMessages(_ context.Context, roomID RoomID, before Cursor, limit int) ([]Message, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	all := append([]Message(nil), s.messages[roomID]...)
	sort.Slice(all, func(i, j int) bool {
		if all[i].CreatedAt().Equal(all[j].CreatedAt()) {
			return all[i].ID() > all[j].ID()
		}
		return all[i].CreatedAt().After(all[j].CreatedAt())
	})
	if beforeID, ok := before.Before(); ok {
		var cut time.Time
		var cutID MessageID
		found := false
		for _, m := range all {
			if m.ID() == beforeID {
				cut, cutID, found = m.CreatedAt(), m.ID(), true
				break
			}
		}
		// A cursor that names no message of this room ends the history: there is nothing before it.
		filtered := make([]Message, 0, len(all))
		for _, m := range all {
			if found && (m.CreatedAt().Before(cut) || (m.CreatedAt().Equal(cut) && m.ID() < cutID)) {
				filtered = append(filtered, m)
			}
		}
		all = filtered
	}
	if limit > 0 && len(all) > limit {
		all = all[:limit]
	}
	// Return oldest→newest for the UI.
	for i, j := 0, len(all)-1; i < j; i, j = i+1, j-1 {
		all[i], all[j] = all[j], all[i]
	}
	return all, nil
}

// Nicknames returns the nicknames of the listed users that have one.
func (s *MemoryStore) Nicknames(_ context.Context, userIDs []auth.UserID) (map[auth.UserID]Nickname, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make(map[auth.UserID]Nickname, len(userIDs))
	for _, id := range userIDs {
		if nickname, ok := s.nicknames[id]; ok {
			out[id] = nickname
		}
	}
	return out, nil
}

// SetNickname stores the nickname of userID.
func (s *MemoryStore) SetNickname(_ context.Context, userID auth.UserID, nickname Nickname) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.nicknames[userID] = nickname
	return nil
}
