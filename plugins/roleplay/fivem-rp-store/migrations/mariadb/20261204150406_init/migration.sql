-- Migration 20261204150406_init
-- Written by kastor 0.2.0 for mariadb on 2026-12-04 15:04:06 UTC.
-- Applied by `kastor migrate deploy`. Edit it before it is applied if you need to;
-- after that, the checksum in _kastor_migrations must keep matching.
--
-- Changes:
--   + Create table valkyr_bans
--   + Create table valkyr_queue
--   + Create table valkyr_trust

-- Create table valkyr_bans
CREATE TABLE `valkyr_bans` (
  `id` INT NOT NULL AUTO_INCREMENT,
  `player` VARCHAR(24) NOT NULL,
  `reason` VARCHAR(255) NOT NULL DEFAULT '',
  `source` VARCHAR(32) NOT NULL DEFAULT 'valkyr',
  `createdAt` DATETIME(3) NOT NULL DEFAULT (UTC_TIMESTAMP(3)),
  `expiresAt` DATETIME(3) NULL,
  `lifted` TINYINT(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) DEFAULT CHARSET = utf8mb4;
CREATE INDEX `valkyr_bans_player_idx` ON `valkyr_bans` (`player`);

-- Create table valkyr_queue
CREATE TABLE `valkyr_queue` (
  `id` INT NOT NULL AUTO_INCREMENT,
  `matchId` VARCHAR(64) NOT NULL,
  `payload` LONGTEXT NOT NULL,
  `createdAt` DATETIME(3) NOT NULL DEFAULT (UTC_TIMESTAMP(3)),
  PRIMARY KEY (`id`)
) DEFAULT CHARSET = utf8mb4;
CREATE INDEX `valkyr_queue_createdAt_idx` ON `valkyr_queue` (`createdAt`);

-- Create table valkyr_trust
CREATE TABLE `valkyr_trust` (
  `id` INT NOT NULL AUTO_INCREMENT,
  `player` VARCHAR(24) NOT NULL,
  `trust` DOUBLE NOT NULL DEFAULT 100,
  `probability` DOUBLE NOT NULL DEFAULT 0,
  `lastAction` VARCHAR(16) NOT NULL DEFAULT 'none',
  `updatedAt` DATETIME(3) NOT NULL DEFAULT (UTC_TIMESTAMP(3)),
  PRIMARY KEY (`id`)
) DEFAULT CHARSET = utf8mb4;
CREATE UNIQUE INDEX `valkyr_trust_player_key` ON `valkyr_trust` (`player`);
