-- Names are no longer copied onto messages: the author id is enough, nicknames come from chat_nicknames.
ALTER TABLE chat_messages DROP COLUMN display_name;
