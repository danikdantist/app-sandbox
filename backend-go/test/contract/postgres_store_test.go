package contract_test

import (
	"context"
	"fmt"
	"net/url"
	"os"
	"sync"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/platform/db"
)

// adminURLEnv names the Postgres the tests create their own databases in. Without it the Postgres
// scenarios are skipped, so the rest of the suite runs anywhere.
const adminURLEnv = "SANDBOX_TEST_DATABASE_URL"

func TestPostgresStoreHonoursTheChatStoreContract(t *testing.T) {
	runChatStoreSuite(t, newPostgresStore)
}

// A user id is checked when it is read back, like any other value from outside.
func TestPostgresStoreRefusesAStoredUserThatIsNotAValidID(t *testing.T) {
	pool := freshPool(t)
	ctx := context.Background()
	mustNoErr(t, db.Migrate(ctx, pool))
	_, err := pool.Exec(ctx, `
		INSERT INTO chat_rooms (id, kind, title, created_by, created_at)
		VALUES (gen_random_uuid(), 'room', 'broken', ' ', now())`)
	mustNoErr(t, err)
	if rooms, err := chat.NewPostgresStore(pool).ListRooms(ctx); err == nil {
		t.Fatalf("rooms = %+v, want an error", rooms)
	}
}

// newPostgresStore returns a store on a fresh database with the migrations applied.
func newPostgresStore(t *testing.T) chat.Store {
	t.Helper()
	pool := freshPool(t)
	mustNoErr(t, db.Migrate(context.Background(), pool))
	return chat.NewPostgresStore(pool)
}

// freshPool creates an empty database, without migrations, and returns a pool on it. The database is dropped
// when the test ends.
func freshPool(t *testing.T) *pgxpool.Pool {
	t.Helper()
	adminURL := os.Getenv(adminURLEnv)
	if adminURL == "" {
		t.Skipf("%s is not set", adminURLEnv)
	}
	ctx := context.Background()

	name := fmt.Sprintf("sandbox_test_%d", time.Now().UnixNano())
	admin, err := pgxpool.New(ctx, adminURL)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := admin.Exec(ctx, "CREATE DATABASE "+name); err != nil {
		admin.Close()
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if _, err := admin.Exec(ctx, "DROP DATABASE IF EXISTS "+name+" WITH (FORCE)"); err != nil {
			t.Logf("test database %s was not dropped: %v", name, err)
		}
		admin.Close()
	})

	u, err := url.Parse(adminURL)
	if err != nil {
		t.Fatal(err)
	}
	u.Path = "/" + name
	pool, err := pgxpool.New(ctx, u.String())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(pool.Close)
	return pool
}

// TestMigrationsTakeTurnsWhenStartedTogether: replicas that start at the same moment must all come up, and the
// schema must be there once they have.
func TestMigrationsTakeTurnsWhenStartedTogether(t *testing.T) {
	pool := freshPool(t)
	const starters = 4
	var wg sync.WaitGroup
	errs := make(chan error, starters)
	for i := 0; i < starters; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			errs <- db.Migrate(context.Background(), pool)
		}()
	}
	wg.Wait()
	close(errs)
	for err := range errs {
		if err != nil {
			t.Fatalf("concurrent Migrate: %v", err)
		}
	}
	if _, err := pool.Exec(context.Background(), `SELECT 1 FROM chat_rooms LIMIT 0`); err != nil {
		t.Fatalf("schema missing after concurrent migrations: %v", err)
	}
}
