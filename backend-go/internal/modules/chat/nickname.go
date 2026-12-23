package chat

import (
	"fmt"
	"strings"
	"unicode"
	"unicode/utf8"
)

// maxNicknameRunes limits the nickname length in characters, not bytes.
const maxNicknameRunes = 32

// Nickname is a chat nickname that passed ParseNickname. The type keeps raw input out of the module.
type Nickname string

// ParseNickname trims raw and checks it once, where the value enters the module.
func ParseNickname(raw string) (Nickname, error) {
	s := strings.TrimSpace(raw)
	if s == "" {
		return "", fmt.Errorf("%w: empty nickname", ErrBadInput)
	}
	if utf8.RuneCountInString(s) > maxNicknameRunes {
		return "", fmt.Errorf("%w: nickname is longer than %d characters", ErrBadInput, maxNicknameRunes)
	}
	for _, r := range s {
		if !allowedNicknameRune(r) {
			return "", fmt.Errorf("%w: nickname has a forbidden character", ErrBadInput)
		}
	}
	return Nickname(s), nil
}

// allowedNicknameRune accepts letters, digits, spaces and a few separators.
func allowedNicknameRune(r rune) bool {
	return unicode.IsLetter(r) || unicode.IsDigit(r) || r == ' ' || r == '_' || r == '-' || r == '.'
}
