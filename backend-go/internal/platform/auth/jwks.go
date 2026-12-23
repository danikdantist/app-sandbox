// Package auth verifies the access tokens that the SSO issues to the sandbox.
package auth

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"sync"
	"time"
)

// ErrKeysUnavailable means the SSO could not be reached and no key is cached for the token.
var ErrKeysUnavailable = errors.New("signing keys unavailable")

// ErrUnknownKey means the SSO answered, but no published key has the token's kid.
var ErrUnknownKey = errors.New("unknown signing key")

// defaultFailureBackoff is how long a failed key load blocks the next attempt when the config leaves it zero.
const defaultFailureBackoff = 5 * time.Second

// KeyCacheConfig is what a KeyCache needs from its caller.
type KeyCacheConfig struct {
	// JWKSURL is the key set. It is given directly, not through the discovery document: that document names the
	// public address of the SSO, which a backend may not reach.
	JWKSURL string
	Client  *http.Client
	// MinRefresh is the shortest time between two successful loads that a kid miss may trigger.
	MinRefresh time.Duration
	// FailureBackoff is how long a failed load blocks the next attempt. Zero means five seconds.
	FailureBackoff time.Duration
	// Now is the clock; nil means time.Now. Tests pass a fake one to move past the backoff without sleeping.
	Now func() time.Time
}

// KeyCache keeps the SSO public keys in memory, indexed by kid.
// It loads the key set only when a token names a kid that is not cached yet. A successful load starts the
// MinRefresh window; a failed one starts a shorter backoff, so a recovering SSO is picked up at once.
// Concurrent loads share one request.
type KeyCache struct {
	cfg KeyCacheConfig

	mu       sync.Mutex
	keys     map[string]*ecdsa.PublicKey
	loadedAt time.Time // set only after a successful load
	retryAt  time.Time // a failed load blocks attempts until this time
	lastErr  error     // what a caller sees while the backoff runs
	inflight *load     // the load in progress, shared by every caller that arrives meanwhile
}

// load is one key-set request that concurrent callers wait for.
type load struct {
	done chan struct{}
	err  error
}

// NewKeyCache returns an empty cache. Call Warm or Key to load the keys.
func NewKeyCache(cfg KeyCacheConfig) *KeyCache {
	if cfg.FailureBackoff <= 0 {
		cfg.FailureBackoff = defaultFailureBackoff
	}
	if cfg.Now == nil {
		cfg.Now = time.Now
	}
	return &KeyCache{cfg: cfg, keys: map[string]*ecdsa.PublicKey{}}
}

// Key returns the public key with the given kid, loading the key set when the kid is unknown.
func (c *KeyCache) Key(ctx context.Context, kid string) (*ecdsa.PublicKey, error) {
	if key, ok := c.cached(kid); ok {
		return key, nil
	}
	if err := c.refresh(ctx); err != nil {
		return nil, err
	}
	if key, ok := c.cached(kid); ok {
		return key, nil
	}
	return nil, ErrUnknownKey
}

// Warm loads the key set before the first request, so the first request does not wait for the SSO.
func (c *KeyCache) Warm(ctx context.Context) error {
	return c.refresh(ctx)
}

func (c *KeyCache) cached(kid string) (*ecdsa.PublicKey, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	key, ok := c.keys[kid]
	return key, ok
}

// refresh makes sure a load has been attempted recently enough and returns its outcome. It returns nil when the
// cached keys are fresh, or the failure of the last attempt while the backoff runs.
func (c *KeyCache) refresh(ctx context.Context) error {
	c.mu.Lock()
	if c.inflight != nil {
		wait := c.inflight
		c.mu.Unlock()
		return waitFor(ctx, wait)
	}
	now := c.cfg.Now()
	if !c.loadedAt.IsZero() && now.Sub(c.loadedAt) < c.cfg.MinRefresh {
		c.mu.Unlock()
		return nil
	}
	if now.Before(c.retryAt) {
		err := c.lastErr
		c.mu.Unlock()
		return err
	}
	current := &load{done: make(chan struct{})}
	c.inflight = current
	c.mu.Unlock()

	// The load outlives the caller that started it: a client that gives up must not fail everyone who waits for it.
	keys, err := fetchKeys(context.WithoutCancel(ctx), c.cfg.Client, c.cfg.JWKSURL)

	c.mu.Lock()
	c.inflight = nil
	if err != nil {
		c.lastErr = fmt.Errorf("%w: %v", ErrKeysUnavailable, err)
		c.retryAt = c.cfg.Now().Add(c.cfg.FailureBackoff)
		current.err = c.lastErr
	} else {
		c.keys = keys
		c.loadedAt = c.cfg.Now()
		c.retryAt = time.Time{}
		c.lastErr = nil
	}
	c.mu.Unlock()

	close(current.done)
	return current.err
}

// waitFor blocks until the shared load finishes or the caller's context ends.
func waitFor(ctx context.Context, l *load) error {
	select {
	case <-l.done:
		return l.err
	case <-ctx.Done():
		return fmt.Errorf("%w: %v", ErrKeysUnavailable, ctx.Err())
	}
}

type jwkSet struct {
	Keys []jwk `json:"keys"`
}

type jwk struct {
	Kty string `json:"kty"`
	Crv string `json:"crv"`
	Kid string `json:"kid"`
	X   string `json:"x"`
	Y   string `json:"y"`
}

func fetchKeys(ctx context.Context, client *http.Client, jwksURL string) (map[string]*ecdsa.PublicKey, error) {
	var set jwkSet
	if err := getJSON(ctx, client, jwksURL, &set); err != nil {
		return nil, err
	}

	keys := make(map[string]*ecdsa.PublicKey, len(set.Keys))
	for _, k := range set.Keys {
		if k.Kty != "EC" || k.Crv != "P-256" || k.Kid == "" {
			continue
		}
		key, err := parseP256(k)
		if err != nil {
			return nil, fmt.Errorf("key %s: %w", k.Kid, err)
		}
		keys[k.Kid] = key
	}
	if len(keys) == 0 {
		return nil, errors.New("key set has no usable ES256 keys")
	}
	return keys, nil
}

// parseP256 builds the public key of one JWK. The uncompressed point 0x04 || X || Y is checked to lie on the curve
// by the standard library, so a forged key is refused here.
func parseP256(k jwk) (*ecdsa.PublicKey, error) {
	x, err := decodeCoordinate(k.X)
	if err != nil {
		return nil, err
	}
	y, err := decodeCoordinate(k.Y)
	if err != nil {
		return nil, err
	}
	if len(x) != p256CoordinateSize || len(y) != p256CoordinateSize {
		return nil, errors.New("coordinate is not 32 bytes")
	}
	point := make([]byte, 0, 1+2*p256CoordinateSize)
	point = append(point, 0x04)
	point = append(point, x...)
	point = append(point, y...)
	key, err := ecdsa.ParseUncompressedPublicKey(elliptic.P256(), point)
	if err != nil {
		return nil, errors.New("point is not on P-256")
	}
	return key, nil
}

// p256CoordinateSize is the byte length of one P-256 coordinate.
const p256CoordinateSize = 32

func decodeCoordinate(value string) ([]byte, error) {
	return base64.RawURLEncoding.DecodeString(value)
}

func getJSON(ctx context.Context, client *http.Client, url string, target any) error {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return err
	}
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode != http.StatusOK {
		return fmt.Errorf("GET %s: status %d", url, resp.StatusCode)
	}
	return json.NewDecoder(resp.Body).Decode(target)
}
