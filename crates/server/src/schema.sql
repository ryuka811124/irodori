PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
  login TEXT PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL CHECK (role IN ('viewer', 'editor', 'admin')), password TEXT NOT NULL
) STRICT;

-- Tokens are stored as hashes: a stolen database opens nothing.
CREATE TABLE IF NOT EXISTS sessions (
  token TEXT PRIMARY KEY, login TEXT NOT NULL REFERENCES users ON DELETE CASCADE, media_key TEXT NOT NULL UNIQUE, until INTEGER NOT NULL
) STRICT;

-- Groups, playlists, layouts and schedule entries: edited as a whole, guarded by a version number.
CREATE TABLE IF NOT EXISTS docs (
  kind TEXT NOT NULL CHECK (kind IN ('group', 'playlist', 'layout', 'entry')), id TEXT NOT NULL,
  version INTEGER NOT NULL, body TEXT NOT NULL, PRIMARY KEY (kind, id)
) STRICT;

CREATE TABLE IF NOT EXISTS media (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL CHECK (kind IN ('image', 'video')),
  state TEXT NOT NULL CHECK (state IN ('waiting', 'working', 'ready', 'failed')), progress INTEGER NOT NULL DEFAULT 0, problem TEXT,
  sha TEXT, size INTEGER NOT NULL DEFAULT 0, mime TEXT, width INTEGER, height INTEGER, ms INTEGER, thumb TEXT,
  created INTEGER NOT NULL, author TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS devices (
  id TEXT PRIMARY KEY, token TEXT NOT NULL UNIQUE, code TEXT UNIQUE, name TEXT, grp TEXT,
  width INTEGER NOT NULL, height INTEGER NOT NULL, created INTEGER NOT NULL, seen INTEGER NOT NULL, status TEXT NOT NULL DEFAULT '{}'
) STRICT;

-- For registering many displays at once without typing a code for each.
CREATE TABLE IF NOT EXISTS keys (
  key TEXT PRIMARY KEY, grp TEXT NOT NULL, uses INTEGER NOT NULL, until INTEGER NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS releases (
  id INTEGER PRIMARY KEY, grp TEXT NOT NULL, hash TEXT NOT NULL, body TEXT NOT NULL, at INTEGER NOT NULL, author TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS releases_by_group ON releases (grp, id);

CREATE TABLE IF NOT EXISTS emergencies (
  id TEXT PRIMARY KEY, body TEXT NOT NULL, groups TEXT NOT NULL, until INTEGER NOT NULL, at INTEGER NOT NULL, author TEXT NOT NULL, ended INTEGER
) STRICT;

CREATE TABLE IF NOT EXISTS log (
  id INTEGER PRIMARY KEY, at INTEGER NOT NULL, who TEXT NOT NULL, what TEXT NOT NULL
) STRICT;
