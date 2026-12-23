-- Chat nicknames belong to the chat module: one row per user that chose a name.
CREATE TABLE chat_nicknames (
    user_id text PRIMARY KEY,
    nickname text NOT NULL CHECK (nickname <> ''),
    updated_at timestamptz NOT NULL DEFAULT now()
);
