package delegation_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"log/slog"
	"strings"
	"testing"

	"dim/app-sandbox-backend/internal/platform/delegation"
)

func TestOnlyTheLinkThatSealedACallerOpensIt(t *testing.T) {
	link := delegation.NewLink()
	caller := link.Seal("secret")
	if got, ok := link.Open(caller); !ok || got != "secret" {
		t.Fatalf("own link = %q, %v", got, ok)
	}
	if got, ok := delegation.NewLink().Open(caller); ok || got != "" {
		t.Fatalf("another link = %q, %v, want nothing", got, ok)
	}
	if got, ok := link.Open(delegation.Caller{}); ok || got != "" {
		t.Fatalf("empty caller = %q, %v, want nothing", got, ok)
	}
}

func TestACallerDoesNotPrintItsCredential(t *testing.T) {
	caller := delegation.NewLink().Seal("secret")
	var out bytes.Buffer
	for _, value := range []any{caller, &caller, []delegation.Caller{caller}, struct{ Caller delegation.Caller }{caller}} {
		fmt.Fprintf(&out, "%v %+v %#v %s\n", value, value, value, value)
		slog.New(slog.NewTextHandler(&out, nil)).Info("call", "caller", value)
		slog.New(slog.NewJSONHandler(&out, nil)).Info("call", "caller", value)
		if raw, err := json.Marshal(value); err == nil {
			out.Write(raw)
		}
	}
	if strings.Contains(out.String(), "secret") {
		t.Fatalf("the credential is printed:\n%s", out.String())
	}
}
