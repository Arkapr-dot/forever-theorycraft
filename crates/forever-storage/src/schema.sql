CREATE TABLE profiles (
    id TEXT PRIMARY KEY NOT NULL,
    created_ms INTEGER NOT NULL,
    head TEXT REFERENCES revisions(id) DEFERRABLE INITIALLY DEFERRED
);
CREATE TABLE revisions (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    parent TEXT REFERENCES revisions(id),
    copied_from TEXT,
    modified_ms INTEGER NOT NULL,
    document TEXT NOT NULL,
    document_hash TEXT NOT NULL
);
CREATE INDEX revisions_by_profile ON revisions(profile_id);
-- Keep only request fingerprints and opaque IDs after deletion. A retry cannot resurrect a profile.
CREATE TABLE operations (
    id TEXT PRIMARY KEY NOT NULL,
    fingerprint TEXT NOT NULL,
    revision TEXT
);
PRAGMA user_version = 1;
