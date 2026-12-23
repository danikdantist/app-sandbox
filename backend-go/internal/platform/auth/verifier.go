package auth

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/golang-jwt/jwt/v5"
)

// ErrInvalidToken means the token is malformed, unsigned by a known key, expired, or meant for another issuer or audience.
var ErrInvalidToken = errors.New("invalid token")

// ErrBlankUserID means a user id is empty once surrounding spaces are removed.
var ErrBlankUserID = errors.New("user id is required")

// UserID is the SSO subject of a signed-in user. Only ParseUserID makes one from text, so an empty id never
// reaches a module.
type UserID string

// ParseUserID trims raw and rejects an empty result.
func ParseUserID(raw string) (UserID, error) {
	s := strings.TrimSpace(raw)
	if s == "" {
		return "", ErrBlankUserID
	}
	return UserID(s), nil
}

// Principal is the authenticated user taken from a verified access token.
type Principal struct {
	Subject UserID
	// ExpiresAt is the moment the token stops being valid.
	ExpiresAt time.Time
}

// Verifier checks ES256 access tokens against one issuer and one audience.
type Verifier struct {
	keys     *KeyCache
	issuer   string
	audience string
}

// NewVerifier builds a verifier that accepts tokens issued by issuer for audience.
func NewVerifier(keys *KeyCache, issuer, audience string) *Verifier {
	return &Verifier{keys: keys, issuer: issuer, audience: audience}
}

// Verify parses raw and returns the principal. Errors wrap ErrInvalidToken, or ErrKeysUnavailable when the SSO cannot be reached.
func (v *Verifier) Verify(ctx context.Context, raw string) (Principal, error) {
	token, err := jwt.Parse(raw, func(t *jwt.Token) (any, error) {
		kid, _ := t.Header["kid"].(string)
		if kid == "" {
			return nil, fmt.Errorf("%w: no kid in header", ErrInvalidToken)
		}
		return v.keys.Key(ctx, kid)
	},
		jwt.WithValidMethods([]string{jwt.SigningMethodES256.Alg()}),
		jwt.WithIssuer(v.issuer),
		jwt.WithAudience(v.audience),
		jwt.WithExpirationRequired(),
	)
	if err != nil {
		if errors.Is(err, ErrKeysUnavailable) {
			return Principal{}, err
		}
		return Principal{}, fmt.Errorf("%w: %v", ErrInvalidToken, err)
	}

	subject, err := token.Claims.GetSubject()
	if err != nil {
		return Principal{}, fmt.Errorf("%w: %w", ErrInvalidToken, err)
	}
	userID, err := ParseUserID(subject)
	if err != nil {
		return Principal{}, fmt.Errorf("%w: %w", ErrInvalidToken, err)
	}
	expiresAt, err := token.Claims.GetExpirationTime()
	if err != nil || expiresAt == nil {
		return Principal{}, fmt.Errorf("%w: no expiry", ErrInvalidToken)
	}
	return Principal{Subject: userID, ExpiresAt: expiresAt.Time}, nil
}
