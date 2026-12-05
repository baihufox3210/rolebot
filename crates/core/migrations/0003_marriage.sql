-- Who each member has picked as their partner. One partner per member per guild.
CREATE TABLE IF NOT EXISTS marriages (
    guild_id   INTEGER NOT NULL,
    user_id    INTEGER NOT NULL,
    target_id  INTEGER NOT NULL,
    how        TEXT    NOT NULL, -- 'daily' | 'forced'
    updated_at INTEGER NOT NULL, -- unix seconds
    PRIMARY KEY (guild_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_marriages_target ON marriages (guild_id, target_id);

-- Affection per (member, partner) pair. Kept when someone switches partners.
CREATE TABLE IF NOT EXISTS affection (
    guild_id  INTEGER NOT NULL,
    user_id   INTEGER NOT NULL,
    target_id INTEGER NOT NULL,
    points    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (guild_id, user_id, target_id)
);

-- Once-a-day actions per member (daily draw, forced marriage).
CREATE TABLE IF NOT EXISTS daily_actions (
    guild_id INTEGER NOT NULL,
    user_id  INTEGER NOT NULL,
    day      INTEGER NOT NULL, -- days since epoch, Taipei time
    action   TEXT    NOT NULL,
    PRIMARY KEY (guild_id, user_id, day, action)
);

-- Members who have spoken recently. The daily draw picks from here.
CREATE TABLE IF NOT EXISTS member_activity (
    guild_id INTEGER NOT NULL,
    user_id  INTEGER NOT NULL,
    last_day INTEGER NOT NULL,
    PRIMARY KEY (guild_id, user_id)
);
