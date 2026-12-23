CREATE TABLE chat_rooms (
    id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind IN ('room', 'dm')),
    title text,
    pair_key text,
    created_by text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT chat_rooms_room_title CHECK (
        (kind = 'room' AND title IS NOT NULL AND pair_key IS NULL)
        OR (kind = 'dm' AND title IS NULL AND pair_key IS NOT NULL)
    )
);

CREATE UNIQUE INDEX chat_rooms_pair_key_uidx ON chat_rooms (pair_key) WHERE pair_key IS NOT NULL;

CREATE TABLE chat_dm_members (
    room_id uuid NOT NULL REFERENCES chat_rooms (id) ON DELETE CASCADE,
    user_id text NOT NULL,
    PRIMARY KEY (room_id, user_id)
);

CREATE TABLE chat_messages (
    id uuid PRIMARY KEY,
    room_id uuid NOT NULL REFERENCES chat_rooms (id) ON DELETE CASCADE,
    author_id text NOT NULL,
    display_name text NOT NULL DEFAULT '',
    body text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX chat_messages_room_created_idx ON chat_messages (room_id, created_at DESC, id DESC);
