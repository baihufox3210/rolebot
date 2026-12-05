-- A panel is one message the bot posted, which members react to for roles.
CREATE TABLE IF NOT EXISTS reaction_role_panels (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    guild_id    INTEGER NOT NULL,
    channel_id  INTEGER NOT NULL,
    message_id  INTEGER NOT NULL UNIQUE,
    title       TEXT    NOT NULL,
    description TEXT    NOT NULL DEFAULT '',
    color       INTEGER,
    created_by  INTEGER NOT NULL,
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_panels_guild ON reaction_role_panels (guild_id);

-- One emoji -> one role mapping inside a panel.
CREATE TABLE IF NOT EXISTS reaction_role_entries (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    panel_id   INTEGER NOT NULL REFERENCES reaction_role_panels (id) ON DELETE CASCADE,
    emoji      TEXT    NOT NULL, -- what we send to Discord: "🎮" or "<:name:id>"
    emoji_key  TEXT    NOT NULL, -- what we match on: normalised unicode or the custom emoji id
    role_id    INTEGER NOT NULL,
    position   INTEGER NOT NULL DEFAULT 0,
    UNIQUE (panel_id, emoji_key)
);

CREATE INDEX IF NOT EXISTS idx_entries_panel ON reaction_role_entries (panel_id);
