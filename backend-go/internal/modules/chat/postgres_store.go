package chat

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"slices"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"dim/auth"
)

// PostgresStore is the production Store.
type PostgresStore struct {
	pool *pgxpool.Pool
}

// NewPostgresStore wraps an open pool (migrations already applied).
func NewPostgresStore(pool *pgxpool.Pool) *PostgresStore {
	return &PostgresStore{pool: pool}
}

func (s *PostgresStore) ListRooms(ctx context.Context) ([]Room, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT id::text, kind, coalesce(title, ''), coalesce(pair_key, ''), created_by, created_at
		FROM chat_rooms WHERE kind = 'room' ORDER BY created_at ASC`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	return scanRooms(ctx, rows)
}

func (s *PostgresStore) CreateRoom(ctx context.Context, room Room) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO chat_rooms (id, kind, title, pair_key, created_by, created_at)
		VALUES ($1::uuid, 'room', $2, NULL, $3, $4)`,
		room.ID(), room.Title(), room.CreatedBy().String(), room.CreatedAt())
	return err
}

// ListDMs returns the DMs of userID with all their members. One query reads the rooms and aggregates the members,
// so the cost does not grow with the number of DMs.
func (s *PostgresStore) ListDMs(ctx context.Context, userID auth.UserID) ([]Room, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT r.id::text, r.kind, coalesce(r.title, ''), coalesce(r.pair_key, ''), r.created_by, r.created_at,
		       array_agg(m.user_id ORDER BY m.user_id)
		FROM chat_rooms r
		INNER JOIN chat_dm_members mine ON mine.room_id = r.id AND mine.user_id = $1
		INNER JOIN chat_dm_members m ON m.room_id = r.id
		WHERE r.kind = 'dm'
		GROUP BY r.id
		ORDER BY r.created_at ASC`, userID.String())
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	out := make([]Room, 0)
	var damaged damagedRows
	defer damaged.log(ctx)
	for rows.Next() {
		var rawMembers []string
		room, err := scanRoom(rows, &rawMembers)
		if err == nil {
			room, err = withStoredMembers(room, rawMembers)
		}
		if damaged.skip(err) {
			continue
		}
		if err != nil {
			return nil, err
		}
		out = append(out, room)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// withStoredMembers returns the room with its members as the database keeps them. One damaged member makes the whole
// DM damaged: without knowing both sides nobody may read it.
func withStoredMembers(room Room, raw []string) (Room, error) {
	members := make(Members, 0, len(raw))
	for _, stored := range raw {
		id, err := parseStoredUser(stored)
		if err != nil {
			return Room{}, damagedRowError{table: "chat_dm_members", rowID: string(room.ID()), cause: err}
		}
		members = append(members, id)
	}
	return room.withMembers(members), nil
}

// damagedRowError is a stored row whose user id is not valid. A list leaves the row out, so it does not take the
// other rows with it. A read of that one row fails.
type damagedRowError struct {
	table string
	rowID string
	cause error // names the problem, never the stored value
}

func (e damagedRowError) Error() string {
	return fmt.Sprintf("damaged row %s in %s: %v", e.rowID, e.table, e.cause)
}

// damagedRows collects the damaged rows that one call leaves out, for one warning about all of them.
type damagedRows struct {
	count int
	some  []string // the first few, described without the stored values
}

// skip reports whether err is about a damaged row, and remembers the row.
func (d *damagedRows) skip(err error) bool {
	var damaged damagedRowError
	if !errors.As(err, &damaged) {
		return false
	}
	d.count++
	if len(d.some) < 5 {
		d.some = append(d.some, damaged.Error())
	}
	return true
}

func (d *damagedRows) log(ctx context.Context) {
	if d.count > 0 {
		slog.WarnContext(ctx, "damaged rows left out", "count", d.count, "some", d.some)
	}
}

// parseStoredUser reads a user id from the database. Only the exact form that String wrote is valid: " alice " is
// not alice, and must not give alice access.
func parseStoredUser(stored string) (auth.UserID, error) {
	id, err := auth.ParseUserID(stored)
	if err == nil && id.String() != stored {
		return auth.UserID{}, errors.New("user id has surrounding spaces")
	}
	return id, err
}

func (s *PostgresStore) FindDMByPair(ctx context.Context, pairKey string) (Room, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, kind, coalesce(title, ''), coalesce(pair_key, ''), created_by, created_at
		FROM chat_rooms WHERE kind = 'dm' AND pair_key = $1`, pairKey)
	r, err := scanRoom(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Room{}, ErrNotFound
	}
	if err != nil {
		return Room{}, err
	}
	return s.withDMMembers(ctx, r)
}

func (s *PostgresStore) CreateDM(ctx context.Context, room Room) error {
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()
	if _, err := tx.Exec(ctx, `
		INSERT INTO chat_rooms (id, kind, title, pair_key, created_by, created_at)
		VALUES ($1::uuid, 'dm', NULL, $2, $3, $4)`,
		room.ID(), room.PairKey(), room.CreatedBy().String(), room.CreatedAt()); err != nil {
		return err
	}
	for _, uid := range room.Members() {
		if _, err := tx.Exec(ctx, `INSERT INTO chat_dm_members (room_id, user_id) VALUES ($1::uuid, $2)`, room.ID(), uid.String()); err != nil {
			return err
		}
	}
	return tx.Commit(ctx)
}

func (s *PostgresStore) GetRoom(ctx context.Context, id RoomID) (Room, error) {
	row := s.pool.QueryRow(ctx, `
		SELECT id::text, kind, coalesce(title, ''), coalesce(pair_key, ''), created_by, created_at
		FROM chat_rooms WHERE id = $1::uuid`, id)
	r, err := scanRoom(row)
	if errors.Is(err, pgx.ErrNoRows) {
		return Room{}, ErrNotFound
	}
	if err != nil {
		return Room{}, err
	}
	if r.IsDM() {
		return s.withDMMembers(ctx, r)
	}
	return r, nil
}

// withDMMembers loads the members of a DM room.
func (s *PostgresStore) withDMMembers(ctx context.Context, r Room) (Room, error) {
	rows, err := s.pool.Query(ctx, `SELECT user_id FROM chat_dm_members WHERE room_id = $1::uuid ORDER BY user_id`, r.ID())
	if err != nil {
		return Room{}, err
	}
	raw, err := pgx.CollectRows(rows, pgx.RowTo[string])
	if err != nil {
		return Room{}, err
	}
	return withStoredMembers(r, raw)
}

func (s *PostgresStore) InsertMessage(ctx context.Context, msg Message) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO chat_messages (id, room_id, author_id, body, created_at)
		VALUES ($1::uuid, $2::uuid, $3, $4, $5)`,
		msg.ID(), msg.RoomID(), msg.AuthorID().String(), msg.Body(), msg.CreatedAt())
	return err
}

// damagedBlock is how many rows are read at a time once damaged messages have left a page short. A small page would
// otherwise take one query for each of them.
const damagedBlock = 100

func (s *PostgresStore) ListMessages(ctx context.Context, roomID RoomID, before Cursor, limit int) ([]Message, error) {
	if limit <= 0 {
		limit = 50
	}
	// Damaged messages do not count towards the page: a short or empty page would look like the end of the history.
	newestFirst := make([]Message, 0, limit)
	var damaged damagedRows
	defer damaged.log(ctx)
	for block := limit; ; block = max(limit, damagedBlock) {
		stored, err := s.messagesBefore(ctx, roomID, before, block)
		if err != nil {
			return nil, err
		}
		for _, row := range stored {
			message, err := row.message()
			if damaged.skip(err) {
				continue
			}
			if err != nil {
				return nil, err
			}
			newestFirst = append(newestFirst, message)
			if len(newestFirst) == limit {
				break
			}
		}
		if len(newestFirst) == limit || len(stored) < block {
			slices.Reverse(newestFirst)
			return newestFirst, nil
		}
		if before, err = ParseCursor(stored[len(stored)-1].id); err != nil {
			return nil, err
		}
	}
}

// storedMessage is a message row whose author is not checked yet.
type storedMessage struct {
	id, room, author string
	body             Body
	createdAt        time.Time
}

func (m storedMessage) message() (Message, error) {
	author, err := parseStoredUser(m.author)
	if err != nil {
		return Message{}, damagedRowError{table: "chat_messages", rowID: m.id, cause: err}
	}
	return NewMessage(MessageID(m.id), RoomID(m.room), author, m.body, m.createdAt), nil
}

// messagesBefore reads up to limit message rows, newest first, that are older than the cursor.
func (s *PostgresStore) messagesBefore(ctx context.Context, roomID RoomID, before Cursor, limit int) ([]storedMessage, error) {
	var rows pgx.Rows
	var err error
	beforeID, hasCursor := before.Before()
	if !hasCursor {
		rows, err = s.pool.Query(ctx, `
			SELECT id::text, room_id::text, author_id, body, created_at
			FROM chat_messages
			WHERE room_id = $1::uuid
			ORDER BY created_at DESC, id DESC
			LIMIT $2`, roomID, limit)
	} else {
		rows, err = s.pool.Query(ctx, `
			SELECT m.id::text, m.room_id::text, m.author_id, m.body, m.created_at
			FROM chat_messages m
			INNER JOIN chat_messages b ON b.id = $2::uuid AND b.room_id = $1::uuid
			WHERE m.room_id = $1::uuid
			  AND (m.created_at, m.id) < (b.created_at, b.id)
			ORDER BY m.created_at DESC, m.id DESC
			LIMIT $3`, roomID, beforeID, limit)
	}
	if err != nil {
		return nil, err
	}
	return pgx.CollectRows(rows, func(row pgx.CollectableRow) (storedMessage, error) {
		var m storedMessage
		err := row.Scan(&m.id, &m.room, &m.author, &m.body, &m.createdAt)
		return m, err
	})
}

type scannable interface {
	Scan(dest ...any) error
}

// scanRoom reads the room columns, and after them the extra columns the query selects.
func scanRoom(row scannable, extra ...any) (Room, error) {
	var (
		id, kind, title, pairKey, rawCreatedBy string
		createdAt                              time.Time
	)
	if err := row.Scan(append([]any{&id, &kind, &title, &pairKey, &rawCreatedBy, &createdAt}, extra...)...); err != nil {
		return Room{}, err
	}
	createdBy, err := parseStoredUser(rawCreatedBy)
	if err != nil {
		return Room{}, damagedRowError{table: "chat_rooms", rowID: id, cause: err}
	}
	return RestoreRoom(RoomID(id), RoomKind(kind), Title(title), pairKey, createdBy, createdAt), nil
}

func scanRooms(ctx context.Context, rows pgx.Rows) ([]Room, error) {
	out := make([]Room, 0)
	var damaged damagedRows
	defer damaged.log(ctx)
	for rows.Next() {
		r, err := scanRoom(rows)
		if damaged.skip(err) {
			continue
		}
		if err != nil {
			return nil, err
		}
		out = append(out, r)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// Nicknames returns the nicknames of the listed users that have one, in one query.
func (s *PostgresStore) Nicknames(ctx context.Context, userIDs []auth.UserID) (map[auth.UserID]Nickname, error) {
	out := make(map[auth.UserID]Nickname, len(userIDs))
	if len(userIDs) == 0 {
		return out, nil
	}
	raw := make([]string, 0, len(userIDs))
	for _, id := range userIDs {
		raw = append(raw, id.String())
	}
	rows, err := s.pool.Query(ctx, `SELECT user_id, nickname FROM chat_nicknames WHERE user_id = ANY($1)`, raw)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	for rows.Next() {
		var rawUser string
		var nickname Nickname
		if err := rows.Scan(&rawUser, &nickname); err != nil {
			return nil, err
		}
		userID, err := parseStoredUser(rawUser)
		if err != nil {
			return nil, fmt.Errorf("stored nickname owner: %w", err)
		}
		out[userID] = nickname
	}
	return out, rows.Err()
}

// SetNickname upserts the nickname of userID.
func (s *PostgresStore) SetNickname(ctx context.Context, userID auth.UserID, nickname Nickname) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO chat_nicknames (user_id, nickname, updated_at)
		VALUES ($1, $2, now())
		ON CONFLICT (user_id) DO UPDATE SET nickname = EXCLUDED.nickname, updated_at = EXCLUDED.updated_at`,
		userID.String(), nickname)
	return err
}
