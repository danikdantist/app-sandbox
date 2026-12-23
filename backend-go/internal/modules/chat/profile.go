package chat

import "dim/app-sandbox-backend/internal/platform/auth"

// Profile is the chat-owned view of one user. The SSO name is not part of it. Its fields are private.
type Profile struct {
	userID   auth.UserID
	nickname Nickname
}

// NewProfile returns the chat profile of a user. An empty nickname means the user has not chosen one yet.
func NewProfile(userID auth.UserID, nickname Nickname) Profile {
	return Profile{userID: userID, nickname: nickname}
}

// UserID returns the user the profile belongs to.
func (p Profile) UserID() auth.UserID { return p.userID }

// Nickname returns the chosen nickname, or "" when there is none.
func (p Profile) Nickname() Nickname { return p.nickname }

// HasNickname reports whether the user has chosen a nickname yet.
func (p Profile) HasNickname() bool {
	return p.nickname != ""
}
