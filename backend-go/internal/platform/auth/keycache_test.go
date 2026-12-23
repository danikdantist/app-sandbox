package auth_test

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"math/big"
	"net/http"
	"net/http/httptest"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"dim/app-sandbox-backend/internal/platform/auth"
)

// fakeClock is a clock the test moves by hand, so backoff and throttle windows pass without sleeping.
type fakeClock struct {
	mu  sync.Mutex
	now time.Time
}

func (c *fakeClock) Now() time.Time {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.now
}

func (c *fakeClock) Advance(d time.Duration) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.now = c.now.Add(d)
}

// jwksServer serves one key with kid k1 while up is set, and 503 while it is not. hits counts the requests.
type jwksServer struct {
	*httptest.Server
	up   atomic.Bool
	hits atomic.Int64
	key  *ecdsa.PrivateKey
}

func newJWKSServer(t *testing.T) *jwksServer {
	t.Helper()
	priv, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	s := &jwksServer{key: priv}
	s.Server = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		s.hits.Add(1)
		if !s.up.Load() {
			http.Error(w, "down", http.StatusServiceUnavailable)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(map[string]any{"keys": []map[string]string{jwkOf(priv, "k1")}})
	}))
	t.Cleanup(s.Close)
	return s
}

// TestKeyCacheRecoversFromAFailedWarmAfterTheBackoff pins the fix for the false 401: a failed Warm must not
// block the next attempt for the whole MinRefresh window. It blocks only for the failure backoff.
func TestKeyCacheRecoversFromAFailedWarmAfterTheBackoff(t *testing.T) {
	sso := newJWKSServer(t)
	clock := &fakeClock{now: time.Unix(1_800_000_000, 0)}
	keys := auth.NewKeyCache(auth.KeyCacheConfig{
		JWKSURL:        sso.URL,
		Client:         sso.Client(),
		MinRefresh:     time.Hour,
		FailureBackoff: 5 * time.Second,
		Now:            clock.Now,
	})
	ctx := context.Background()
	if err := keys.Warm(ctx); !errors.Is(err, auth.ErrKeysUnavailable) {
		t.Fatalf("Warm = %v, want ErrKeysUnavailable", err)
	}

	sso.up.Store(true)
	if _, err := keys.Key(ctx, "k1"); !errors.Is(err, auth.ErrKeysUnavailable) {
		t.Fatalf("Key inside the backoff = %v, want ErrKeysUnavailable", err)
	}
	clock.Advance(5 * time.Second)
	if _, err := keys.Key(ctx, "k1"); err != nil {
		t.Fatalf("Key after the backoff = %v, want the key", err)
	}
}

// TestKeyCacheDoesNotAskTheSSOAgainInsideTheBackoff keeps a down SSO from being hammered by every request.
func TestKeyCacheDoesNotAskTheSSOAgainInsideTheBackoff(t *testing.T) {
	sso := newJWKSServer(t)
	clock := &fakeClock{now: time.Unix(1_800_000_000, 0)}
	keys := auth.NewKeyCache(auth.KeyCacheConfig{JWKSURL: sso.URL, Client: sso.Client(), MinRefresh: time.Hour, Now: clock.Now})
	ctx := context.Background()
	_ = keys.Warm(ctx)
	before := sso.hits.Load()

	for i := 0; i < 10; i++ {
		_, _ = keys.Key(ctx, "k1")
	}
	if got := sso.hits.Load() - before; got != 0 {
		t.Fatalf("requests inside the backoff = %d, want 0", got)
	}
}

// TestKeyCacheSharesOneLoadBetweenConcurrentCallers: a burst of unknown kids makes one request, not one each.
func TestKeyCacheSharesOneLoadBetweenConcurrentCallers(t *testing.T) {
	sso := newJWKSServer(t)
	sso.up.Store(true)
	keys := auth.NewKeyCache(auth.KeyCacheConfig{JWKSURL: sso.URL, Client: sso.Client(), MinRefresh: time.Hour})

	var wg sync.WaitGroup
	errs := make(chan error, 50)
	for i := 0; i < 50; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			_, err := keys.Key(context.Background(), "k1")
			errs <- err
		}()
	}
	wg.Wait()
	close(errs)
	for err := range errs {
		if err != nil {
			t.Fatalf("Key = %v, want the key for every caller", err)
		}
	}
	if got := sso.hits.Load(); got != 1 {
		t.Fatalf("SSO requests = %d, want 1 shared load", got)
	}
}

func jwkOf(priv *ecdsa.PrivateKey, kid string) map[string]string {
	return map[string]string{
		"kty": "EC",
		"crv": "P-256",
		"kid": kid,
		"alg": "ES256",
		"use": "sig",
		"x":   coordinate(priv.X),
		"y":   coordinate(priv.Y),
	}
}

func coordinate(v *big.Int) string {
	raw := make([]byte, 32)
	b := v.Bytes()
	copy(raw[32-len(b):], b)
	return base64.RawURLEncoding.EncodeToString(raw)
}
