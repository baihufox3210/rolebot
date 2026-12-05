-- Text shown on the panel button next to the emoji. Empty = emoji only.
ALTER TABLE reaction_role_entries ADD COLUMN label TEXT NOT NULL DEFAULT '';
