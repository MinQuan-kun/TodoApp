-- Migration 0003: Notes, subtasks checklist, recurring tasks, and user recovery code hash

ALTER TABLE tasks ADD COLUMN notes TEXT NOT NULL DEFAULT '';
ALTER TABLE tasks ADD COLUMN subtasks_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE tasks ADD COLUMN recurrence TEXT NOT NULL DEFAULT 'none';

ALTER TABLE users ADD COLUMN recovery_hash TEXT;
