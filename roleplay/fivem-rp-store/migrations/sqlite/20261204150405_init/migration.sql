-- Migration 20261204150405_init
-- Written by kastor 0.2.0 for sqlite on 2026-12-04 15:04:05 UTC.
-- Applied by `kastor migrate deploy`. Edit it before it is applied if you need to;
-- after that, the checksum in _kastor_migrations must keep matching.
--
-- Changes:
--   + Create table valkyr_bans
--   + Create table valkyr_queue
--   + Create table valkyr_trust

-- Create table valkyr_bans
CREATE TABLE "valkyr_bans" (
  "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
  "player" VARCHAR(24) NOT NULL,
  "reason" VARCHAR(255) NOT NULL DEFAULT '',
  "source" VARCHAR(32) NOT NULL DEFAULT 'valkyr',
  "createdAt" DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  "expiresAt" DATETIME,
  "lifted" BOOLEAN NOT NULL DEFAULT 0
);
CREATE INDEX "valkyr_bans_player_idx" ON "valkyr_bans" ("player");

-- Create table valkyr_queue
CREATE TABLE "valkyr_queue" (
  "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
  "matchId" VARCHAR(64) NOT NULL,
  "payload" TEXT NOT NULL,
  "createdAt" DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX "valkyr_queue_createdAt_idx" ON "valkyr_queue" ("createdAt");

-- Create table valkyr_trust
CREATE TABLE "valkyr_trust" (
  "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
  "player" VARCHAR(24) NOT NULL,
  "trust" REAL NOT NULL DEFAULT 100,
  "probability" REAL NOT NULL DEFAULT 0,
  "lastAction" VARCHAR(16) NOT NULL DEFAULT 'none',
  "updatedAt" DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE UNIQUE INDEX "valkyr_trust_player_key" ON "valkyr_trust" ("player");
