-- Which actions run without asking: ask, edits, auto or all.
ALTER TABLE sessions ADD COLUMN approval TEXT NOT NULL DEFAULT 'ask';
