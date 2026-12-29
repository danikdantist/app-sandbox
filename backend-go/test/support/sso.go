// Package support holds the helpers that blackbox and contract tests share: a fake SSO that publishes a
// JWKS, token minting, an in-memory Connect client and a fake ws-common. Tests import it instead of
// copying the helpers into every file.
package support

import (
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"math/big"
	"net/http"
	"net/http/httptest"
	"sync"
	"testing"
	"time"

	"github.com/golang-jwt/jwt/v5"

	"dim/app-sandbox-backend/internal/api"
	"dim/app-sandbox-backend/internal/platform/delegation"
	"dim/auth"
)

// Audience is the audience the sandbox accepts in access tokens.
const Audience = "api://app-sandbox"

// ClientID is the application the sandbox accepts tokens of.
const ClientID = "app-sandbox"

// FixedNow is the clock the modules use in tests, so greetings and toasts have stable text.
var FixedNow = time.Date(2026, 11, 21, 10, 0, 7, 0, time.UTC)

// SSO is a fake issuer that serves a JWKS. Tests publish keys, and rotate them by publishing more.
type SSO struct {
	*httptest.Server

	mu   sync.Mutex
	keys []jwkEntry
}

type jwkEntry struct {
	Kty string `json:"kty"`
	Crv string `json:"crv"`
	Kid string `json:"kid"`
	Alg string `json:"alg"`
	Use string `json:"use"`
	X   string `json:"x"`
	Y   string `json:"y"`
}

// NewSSO starts a fake issuer that is closed when the test ends.
func NewSSO(t *testing.T) *SSO {
	t.Helper()
	sso := &SSO{}
	mux := http.NewServeMux()
	sso.Server = httptest.NewServer(mux)
	t.Cleanup(sso.Close)

	mux.HandleFunc("GET /.well-known/jwks.json", func(w http.ResponseWriter, _ *http.Request) {
		sso.mu.Lock()
		defer sso.mu.Unlock()
		writeJSON(w, map[string]any{"keys": sso.keys})
	})
	return sso
}

// JWKSURL is where the sandbox reads the key set.
func (s *SSO) JWKSURL() string {
	return s.URL + "/.well-known/jwks.json"
}

// Publish adds a key to the JWKS and returns the private key that signs tokens for kid.
func (s *SSO) Publish(t *testing.T, kid string) *ecdsa.PrivateKey {
	t.Helper()
	priv, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.keys = append(s.keys, jwkEntry{
		Kty: "EC",
		Crv: "P-256",
		Kid: kid,
		Alg: "ES256",
		Use: "sig",
		X:   encodeCoordinate(priv.X),
		Y:   encodeCoordinate(priv.Y),
	})
	return priv
}

// Token signs a valid access token for subject: issued by this SSO, for the sandbox audience, valid for five minutes.
func (s *SSO) Token(t *testing.T, kid string, signer *ecdsa.PrivateKey, subject string) string {
	t.Helper()
	return Mint(t, TokenSpec{
		Kid:      kid,
		Signer:   signer,
		Issuer:   s.URL,
		Audience: Audience,
		Expires:  time.Now().Add(5 * time.Minute),
		Subject:  subject,
	})
}

// TokenSpec describes a token to sign. Negative tests change one field of a valid spec.
type TokenSpec struct {
	Kid      string
	Signer   *ecdsa.PrivateKey
	Issuer   string
	Audience string
	Expires  time.Time
	// Subject defaults to "user-1" when empty.
	Subject string
	// Client defaults to ClientID when empty.
	Client string
}

// Mint signs spec as an ES256 token.
func Mint(t *testing.T, spec TokenSpec) string {
	t.Helper()
	sub := spec.Subject
	if sub == "" {
		sub = "user-1"
	}
	client := spec.Client
	if client == "" {
		client = ClientID
	}
	claims := jwt.MapClaims{
		"iss":       spec.Issuer,
		"aud":       spec.Audience,
		"sub":       sub,
		"client_id": client,
		"exp":       jwt.NewNumericDate(spec.Expires),
		"iat":       jwt.NewNumericDate(time.Now()),
	}
	token := jwt.NewWithClaims(jwt.SigningMethodES256, claims)
	token.Header["kid"] = spec.Kid
	signed, err := token.SignedString(spec.Signer)
	if err != nil {
		t.Fatal(err)
	}
	return signed
}

// NewVerifier builds the sandbox's token verifier against sso, with the same policy as the composition root.
// The policy the root really uses is covered by TestTheRunningSandboxAcceptsOnlyItsOwnTokens.
func NewVerifier(t *testing.T, sso *SSO, opts ...auth.Option) *auth.Verifier {
	t.Helper()
	verifier, err := auth.NewVerifier(auth.Config{
		Issuer:         sso.URL,
		Audience:       Audience,
		JWKSURL:        sso.JWKSURL(),
		AllowedClients: []string{ClientID},
	}, opts...)
	if err != nil {
		t.Fatal(err)
	}
	return verifier
}

// NewAuthenticator builds the authenticator of the API over NewVerifier. The relay tests link it to a peer themselves.
func NewAuthenticator(t *testing.T, sso *SSO, opts ...auth.Option) *api.BearerAuthenticator {
	t.Helper()
	return api.NewBearerAuthenticator(NewVerifier(t, sso, opts...), delegation.NewLink())
}

// User returns the id of a test user. It panics on text that is not a valid id.
func User(raw string) auth.UserID {
	id, err := auth.ParseUserID(raw)
	if err != nil {
		panic(err)
	}
	return id
}

func encodeCoordinate(v *big.Int) string {
	raw := make([]byte, 32)
	b := v.Bytes()
	copy(raw[32-len(b):], b)
	return base64.RawURLEncoding.EncodeToString(raw)
}

func writeJSON(w http.ResponseWriter, body any) {
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(body)
}
