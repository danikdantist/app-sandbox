package support

import (
	"context"
	"fmt"
	"net/url"
	"os"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
)

// adminURLEnv names the Postgres the tests create their own databases in. Without it the Postgres scenarios are
// skipped, so the rest of the suite runs anywhere.
const adminURLEnv = "SANDBOX_TEST_DATABASE_URL"

// FreshDatabase creates an empty database, without migrations, and returns its URL. The database is dropped when the
// test ends.
func FreshDatabase(t *testing.T) string {
	t.Helper()
	adminURL := os.Getenv(adminURLEnv)
	if adminURL == "" {
		t.Skipf("%s is not set", adminURLEnv)
	}
	ctx := context.Background()

	name := fmt.Sprintf("sandbox_test_%d", time.Now().UnixNano())
	admin, err := pgx.Connect(ctx, adminURL)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = admin.Close(ctx) })
	if _, err := admin.Exec(ctx, "CREATE DATABASE "+name); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if _, err := admin.Exec(ctx, "DROP DATABASE IF EXISTS "+name+" WITH (FORCE)"); err != nil {
			t.Logf("test database %s was not dropped: %v", name, err)
		}
	})

	u, err := url.Parse(adminURL)
	if err != nil {
		t.Fatal(err)
	}
	u.Path = "/" + name
	return u.String()
}
