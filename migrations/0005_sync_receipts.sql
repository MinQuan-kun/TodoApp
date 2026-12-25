-- A device can upload a change long after its local updated_at.
-- Preserve the edit timestamp for conflict resolution and track arrival separately.
ALTER TABLE tasks ADD COLUMN received_at TEXT;
ALTER TABLE projects ADD COLUMN received_at TEXT;
