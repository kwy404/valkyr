---
title: 設定
description: valkyr.toml のすべてのオプションの型、既定値、意味。Rust のソースから生成しているので、常にバイナリと一致します。
---

`valkyr init` はコメント付きの `valkyr.toml` を書き出します。省略したフィールドは既定値のままで、未知のフィールドは拒否されるので、タイプミスは無視されずに起動時にはっきりと失敗します。このページの表は、ビルド時に Rust のソースから生成しています。

::: tip 秘密情報
API キー、Webhook のシークレット、データベースのパスワードはバージョン管理に含めないでください。データベースの URL は、ファイルの代わりに `VALKYR_DATABASE_URL` から読み込めます。
:::

## サーバー {#server}

リスナー、上限、永続化。

@gen config crates/valkyr-server/src/config.rs ServerSection prefix=server

## API キー {#api-keys}

呼び出し元ごとに `[[keys]]` のエントリを 1 つ作ります。ロールは `ingest` (テレメトリーの送信、クライアントセッション、アクションのポーリング)、`read` (信頼度、判定、証拠)、`review` (陪審のエンドポイント)、`moderator` (BAN、警告、キック、異議申し立て、アカウントのリンク)、`admin` (すべて) です。

@gen config crates/valkyr-server/src/config.rs KeyConfig prefix=keys

## Webhook {#webhooks}

受信先ごとに `[[webhooks]]` のエントリを 1 つ作ります。署名については [Webhook](doc:webhooks) をご覧ください。

@gen config crates/valkyr-server/src/config.rs WebhookConfig prefix=webhooks

## ストレージ {#storage}

@gen config crates/valkyr-server/src/config.rs StorageSection prefix=storage

## レビュー陪審 {#review-jury}

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review

## BAN {#bans}

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans

## アカウントのリンク {#account-links}

@gen config crates/valkyr-server/src/config.rs LinksSection prefix=links

## Guard の信号 {#guard-signals}

@gen config crates/valkyr-server/src/config.rs GuardSection prefix=guard

## ライブストリーム {#live-stream}

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream

## クライアントセッション {#client-sessions}

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## エンジン {#engine}

`[engine]` の下にあるものはすべて `valkyr-core` の設定です。

@gen config crates/valkyr-core/src/config.rs Config prefix=engine

### 信頼度とポリシー {#trust-and-policy}

@gen config crates/valkyr-core/src/trust.rs TrustConfig prefix=engine.trust

@gen config crates/valkyr-core/src/trust.rs Policy prefix=engine.trust.policy

### 移動 {#movement}

@gen config crates/valkyr-core/src/movement.rs MovementConfig prefix=engine.movement

### 戦闘 {#combat}

@gen config crates/valkyr-core/src/combat.rs CombatConfig prefix=engine.combat

### エイム {#aim}

@gen config crates/valkyr-core/src/aim.rs AimConfig prefix=engine.aim

### 情報 {#information}

@gen config crates/valkyr-core/src/info.rs InfoConfig prefix=engine.info

### ネットワーク {#network}

@gen config crates/valkyr-core/src/network.rs NetworkConfig prefix=engine.network

### 経済 {#economy}

@gen config crates/valkyr-core/src/economy.rs EconomyConfig prefix=engine.economy

### 可視性 {#visibility}

@gen config crates/valkyr-core/src/visibility.rs CullConfig prefix=engine.visibility

### サーバー側の事実 {#server-truth}

@gen config crates/valkyr-core/src/state.rs StateConfig prefix=engine.state

### 母集団とアカウント {#population-and-accounts}

@gen config crates/valkyr-core/src/config.rs PopulationConfig prefix=engine.population

@gen config crates/valkyr-core/src/config.rs AccountConfig prefix=engine.accounts

## 完全な設定例 {#the-full-example}

これは `docs/config.example.toml` で、`valkyr init` が元にしているファイルです。

@gen example-config
