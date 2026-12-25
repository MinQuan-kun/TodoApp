CREATE TABLE IF NOT EXISTS miku_proposals (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires INTEGER NOT NULL,
    payload TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_miku_expiry ON miku_proposals(expires);
CREATE INDEX IF NOT EXISTS idx_planner ON tasks(user_id, deleted_at, due_at);
