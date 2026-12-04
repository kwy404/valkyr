-- valkyr-server schema, version 1. Portable SQL for SQLite and PostgreSQL;
-- {id_pk} becomes an auto increment primary key of the dialect. Records are
-- JSON text so the schema does not change with every field.

CREATE TABLE trust (
    player BIGINT PRIMARY KEY,
    record TEXT NOT NULL,
    updated_ms BIGINT NOT NULL
);

CREATE TABLE trust_history (
    player BIGINT NOT NULL,
    seq BIGINT NOT NULL,
    at_ms BIGINT NOT NULL,
    action TEXT NOT NULL,
    probability DOUBLE PRECISION NOT NULL,
    verdict TEXT NOT NULL,
    PRIMARY KEY (player, seq)
);

CREATE TABLE bans (
    id BIGINT PRIMARY KEY,
    player BIGINT NOT NULL,
    kind TEXT NOT NULL,
    scope TEXT NOT NULL,
    status TEXT NOT NULL,
    created_ms BIGINT NOT NULL,
    expires_ms BIGINT,
    record TEXT NOT NULL
);
CREATE INDEX bans_player ON bans (player);

CREATE TABLE appeals (
    id BIGINT PRIMARY KEY,
    ban_id BIGINT NOT NULL,
    player BIGINT NOT NULL,
    status TEXT NOT NULL,
    filed_ms BIGINT NOT NULL,
    record TEXT NOT NULL
);

CREATE TABLE warnings (
    id BIGINT PRIMARY KEY,
    player BIGINT NOT NULL,
    at_ms BIGINT NOT NULL,
    record TEXT NOT NULL
);

CREATE TABLE kicks (
    id BIGINT PRIMARY KEY,
    player BIGINT NOT NULL,
    at_ms BIGINT NOT NULL,
    record TEXT NOT NULL
);

CREATE TABLE waves (
    id BIGINT PRIMARY KEY,
    executed_ms BIGINT NOT NULL,
    record TEXT NOT NULL
);

CREATE TABLE audit_log (
    id {id_pk},
    at_ms BIGINT NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    target TEXT NOT NULL,
    detail TEXT NOT NULL
);

CREATE TABLE account_links (
    token_hash TEXT NOT NULL,
    account BIGINT NOT NULL,
    kind TEXT NOT NULL,
    PRIMARY KEY (token_hash, account, kind)
);
CREATE INDEX account_links_account ON account_links (account);

CREATE TABLE account_seen (
    account BIGINT PRIMARY KEY,
    last_seen_ms BIGINT NOT NULL
);

CREATE TABLE api_keys (
    name TEXT PRIMARY KEY,
    key_sha256 TEXT NOT NULL UNIQUE,
    roles TEXT NOT NULL,
    juror BIGINT,
    rate_per_sec DOUBLE PRECISION,
    rate_burst DOUBLE PRECISION,
    source TEXT NOT NULL,
    updated_ms BIGINT NOT NULL
);

CREATE TABLE webhooks (
    name TEXT PRIMARY KEY,
    url TEXT NOT NULL,
    record TEXT NOT NULL,
    source TEXT NOT NULL,
    updated_ms BIGINT NOT NULL
);

CREATE TABLE rules (
    rule TEXT PRIMARY KEY,
    llr DOUBLE PRECISION NOT NULL,
    source TEXT NOT NULL,
    updated_ms BIGINT NOT NULL
);

CREATE TABLE documents (
    name TEXT PRIMARY KEY,
    body TEXT NOT NULL,
    updated_ms BIGINT NOT NULL
);
