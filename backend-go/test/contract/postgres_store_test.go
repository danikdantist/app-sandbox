package contract_test

import (
	"bytes"
	"context"
	"fmt"
	"log/slog"
	"strings"
	"sync"
	"sync/atomic"
	"testing"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"dim/app-sandbox-backend/internal/modules/chat"
	"dim/app-sandbox-backend/internal/platform/db"
	"dim/app-sandbox-backend/test/support"
)

func TestPostgresStoreHonoursTheChatStoreContract(t *testing.T) {
	runChatStoreSuite(t, newPostgresStore)
}

// badUserIDs are stored values that are not user ids. The last one names alice only after trimming, and alice must
// not get what belongs to it.
var badUserIDs = []string{"", " ", "line\nbreak", strings.Repeat("x", 257), " alice "}

func TestPostgresStoreLeavesOutARoomWithADamagedCreator(t *testing.T) {
	store, pool := newPostgresStoreWithPool(t)
	ctx := context.Background()
	log := captureLog(t)
	mustNoErr(t, store.CreateRoom(ctx, newRoom("first", at(1))))
	var damaged []string
	for _, bad := range badUserIDs {
		damaged = append(damaged, insertRow(t, pool, `
			INSERT INTO chat_rooms (id, kind, title, created_by, created_at)
			VALUES (gen_random_uuid(), 'room', 'damaged', $1, $2) RETURNING id::text`, bad, at(2)))
	}
	mustNoErr(t, store.CreateRoom(ctx, newRoom("last", at(3))))

	rooms, err := store.ListRooms(ctx)
	mustNoErr(t, err)
	if got := titles(rooms); len(got) != 2 || got[0] != "first" || got[1] != "last" {
		t.Fatalf("rooms = %v, want [first last]", got)
	}
	wantOneWarning(t, log, damaged)
	for _, id := range damaged {
		if room, err := store.GetRoom(ctx, chat.RoomID(id)); err == nil {
			t.Fatalf("a damaged room is given out: %+v", room)
		}
	}
}

func TestPostgresStoreGivesNobodyADamagedDM(t *testing.T) {
	store, pool := newPostgresStoreWithPool(t)
	ctx := context.Background()
	log := captureLog(t)
	good := newDM(t, alice, bob, at(1))
	mustNoErr(t, store.CreateDM(ctx, good))

	insertDM := func(pairKey, createdBy string, members ...string) string {
		id := insertRow(t, pool, `
			INSERT INTO chat_rooms (id, kind, pair_key, created_by, created_at)
			VALUES (gen_random_uuid(), 'dm', $1, $2, $3) RETURNING id::text`, pairKey, createdBy, at(2))
		for _, member := range members {
			_, err := pool.Exec(ctx, `INSERT INTO chat_dm_members (room_id, user_id) VALUES ($1::uuid, $2)`, id, member)
			mustNoErr(t, err)
		}
		return id
	}
	var damaged []string
	for i, bad := range badUserIDs {
		damaged = append(damaged,
			insertDM(fmt.Sprintf("member-%d", i), "alice", "alice", bad),
			insertDM(fmt.Sprintf("creator-%d", i), bad, "alice", "carol"))
	}

	dms, err := store.ListDMs(ctx, alice)
	mustNoErr(t, err)
	if len(dms) != 1 || dms[0].ID() != good.ID() {
		t.Fatalf("dms = %+v, want only the good one", dms)
	}
	wantOneWarning(t, log, damaged)
	for _, id := range damaged {
		if dm, err := store.GetRoom(ctx, chat.RoomID(id)); err == nil {
			t.Errorf("a damaged DM is given out by id: %+v", dm)
		}
	}
	for i := range badUserIDs {
		for _, pairKey := range []string{fmt.Sprintf("member-%d", i), fmt.Sprintf("creator-%d", i)} {
			if dm, err := store.FindDMByPair(ctx, pairKey); err == nil {
				t.Errorf("a damaged DM is given out by its pair: %+v", dm)
			}
		}
	}
}

// Damaged messages do not count towards the page, so a reader who pages by the oldest message sees all the others.
func TestPostgresStorePagesPastDamagedMessages(t *testing.T) {
	store, pool := newPostgresStoreWithPool(t)
	ctx := context.Background()
	log := captureLog(t)
	room := newRoom("room", at(0))
	mustNoErr(t, store.CreateRoom(ctx, room))
	var damaged []string
	// Oldest first: a good message, more damaged ones than a page holds, and so on.
	for i, good := range []bool{true, true, false, false, false, false, false, true, false, true, true} {
		if good {
			mustNoErr(t, store.InsertMessage(ctx, chat.NewMessage(chat.MessageID(uuid.NewString()), room.ID(), alice,
				chat.Body(fmt.Sprintf("m%d", i)), at(i))))
			continue
		}
		damaged = append(damaged, insertRow(t, pool, `
			INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
			VALUES (gen_random_uuid(), $1::uuid, $2, 'damaged', $3) RETURNING id::text`,
			room.ID(), badUserIDs[i%len(badUserIDs)], at(i)))
	}

	var pages []string
	before := chat.Cursor{}
	for range 10 {
		page, err := store.ListMessages(ctx, room.ID(), before, 2)
		mustNoErr(t, err)
		if len(page) == 0 {
			break
		}
		var bodies []string
		for _, message := range page {
			bodies = append(bodies, string(message.Body()))
		}
		pages = append(pages, strings.Join(bodies, " "))
		before, err = chat.ParseCursor(string(page[0].ID()))
		mustNoErr(t, err)
	}
	if got := strings.Join(pages, " | "); got != "m9 m10 | m1 m7 | m0" {
		t.Fatalf("pages = %q, want all good messages", got)
	}
	wantOneWarning(t, log, damaged)
}

func TestPostgresStoreReadsPastManyDamagedMessagesInBlocks(t *testing.T) {
	ctx := context.Background()
	cfg, err := pgxpool.ParseConfig(support.FreshDatabase(t))
	mustNoErr(t, err)
	var queries queryCounter
	cfg.ConnConfig.Tracer = &queries
	pool, err := pgxpool.NewWithConfig(ctx, cfg)
	mustNoErr(t, err)
	t.Cleanup(pool.Close)
	mustNoErr(t, db.Migrate(ctx, pool))
	store := chat.NewPostgresStore(pool)

	room := newRoom("room", at(0))
	mustNoErr(t, store.CreateRoom(ctx, room))
	good := chat.NewMessage(chat.MessageID(uuid.NewString()), room.ID(), alice, "good", at(0))
	mustNoErr(t, store.InsertMessage(ctx, good))
	rows, err := pool.Query(ctx, `
		INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
		SELECT gen_random_uuid(), $1::uuid, ' alice ', 'damaged', $2::timestamptz + n * interval '1 second'
		FROM generate_series(1, 250) n RETURNING id::text`, room.ID(), at(0))
	mustNoErr(t, err)
	damaged, err := pgx.CollectRows(rows, pgx.RowTo[string])
	mustNoErr(t, err)

	log := captureLog(t)
	queries.Store(0)
	page, err := store.ListMessages(ctx, room.ID(), chat.Cursor{}, 1)
	mustNoErr(t, err)
	if len(page) != 1 || page[0].ID() != good.ID() {
		t.Fatalf("page = %+v, want the good message", page)
	}
	if n := queries.Load(); n > 4 {
		t.Errorf("the page took %d queries, want at most 4", n)
	}
	wantOneWarning(t, log, damaged)
}

// queryCounter counts the queries of a pool.
type queryCounter struct{ atomic.Int64 }

func (c *queryCounter) TraceQueryStart(ctx context.Context, _ *pgx.Conn, _ pgx.TraceQueryStartData) context.Context {
	c.Add(1)
	return ctx
}

func (*queryCounter) TraceQueryEnd(context.Context, *pgx.Conn, pgx.TraceQueryEndData) {}

// insertRow runs an INSERT that returns the id of the new row.
func insertRow(t *testing.T, pool *pgxpool.Pool, sql string, args ...any) string {
	t.Helper()
	var id string
	mustNoErr(t, pool.QueryRow(context.Background(), sql, args...).Scan(&id))
	return id
}

// captureLog collects what the default logger writes during the test.
func captureLog(t *testing.T) *bytes.Buffer {
	t.Helper()
	var out bytes.Buffer
	previous := slog.Default()
	slog.SetDefault(slog.New(slog.NewJSONHandler(&out, nil)))
	t.Cleanup(func() { slog.SetDefault(previous) })
	return &out
}

// wantOneWarning checks that the log has one line, which counts the damaged rows, names a few of them and shows none of
// the damaged values.
func wantOneWarning(t *testing.T, log *bytes.Buffer, rowIDs []string) {
	t.Helper()
	text := log.String()
	if lines := strings.Count(text, "\n"); lines != 1 {
		t.Fatalf("the log has %d lines, want 1:\n%s", lines, text)
	}
	if want := fmt.Sprintf(`"count":%d,`, len(rowIDs)); !strings.Contains(text, want) {
		t.Errorf("the warning does not say %s: %s", want, text)
	}
	named := 0
	for _, id := range rowIDs {
		if strings.Contains(text, id) {
			named++
		}
	}
	if named != min(len(rowIDs), 5) {
		t.Errorf("the warning names %d damaged rows, want at most 5 of %d", named, len(rowIDs))
	}
	for _, bad := range []string{`line\nbreak`, strings.Repeat("x", 257), " alice "} {
		if strings.Contains(text, bad) {
			t.Errorf("the log shows the damaged value %q", bad)
		}
	}
}

// newPostgresStore returns a store on a fresh database with the migrations applied.
func newPostgresStore(t *testing.T) chat.Store {
	t.Helper()
	store, _ := newPostgresStoreWithPool(t)
	return store
}

// newPostgresStoreWithPool also returns the pool, for rows that the store itself would never write.
func newPostgresStoreWithPool(t *testing.T) (chat.Store, *pgxpool.Pool) {
	t.Helper()
	pool := freshPool(t)
	mustNoErr(t, db.Migrate(context.Background(), pool))
	return chat.NewPostgresStore(pool), pool
}

// freshPool returns a pool on an empty database, without migrations, that is dropped when the test ends.
func freshPool(t *testing.T) *pgxpool.Pool {
	t.Helper()
	pool, err := pgxpool.New(context.Background(), support.FreshDatabase(t))
	mustNoErr(t, err)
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
