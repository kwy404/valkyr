---
title: Webhook
description: 判定、アクション、レビュー、BAN、異議申し立て、Guard の信号のための署名付き Webhook イベントと、Node、Python、Go、C# での検証方法。
---

valkyr-server は、すべての決定をあなた自身のサービスにプッシュできます。モデレーション用のボット、チャットチャンネルへの中継、ゲームのバックエンドなどです。受信先ごとに `[[webhooks]]` のエントリを 1 つ追加します。

```toml
[[webhooks]]
name = "moderation"
url = "http://127.0.0.1:9000/valkyr"
secret = "a long random string"
events = ["verdict", "action", "review.closed", "ban.created", "appeal.filed"]
min_action = "review"
format = "json"   # or "discord"
```

ネイティブに配信できるのは `http://` の URL だけです。https の受信先には、小さなローカルの中継かリバースプロキシを動かし、`url` をそこに向けてください。

## イベントの種類

`verdict`、`action`、`review.closed`、`kick`、`warning`、`ban.created`、`ban.activated`、`ban.updated`、`ban.revoked`、`ban.expired`、`wave.executed`、`appeal.filed`、`appeal.decided`、`guard.signal`。それぞれに `docs/schemas/` の JSON Schema と、[API リファレンス](doc:api)のエントリがあります。

`verdict` イベントは次のような形です。

@gen webhook-example verdict

## ヘッダー

| ヘッダー | 値 |
|---|---|
| `Valkyr-Event` | イベントの種類。 |
| `Valkyr-Delivery` | 一意の ID。再試行でも同じ ID を使うので、重複を破棄できます。 |
| `Valkyr-Signature` | `t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |

## 署名を検証する

タイムスタンプ、ドット、生のボディのバイト列に対して HMAC を計算し、定数時間で比較し、手元の時計から 5 分以上ずれたタイムスタンプは拒否します。JSON を解析する前に検証してください。

@gen webhook-verify

Node と Python の版は valkyr-server の署名に対して実行済みです。Go と C# の版は同じ手順に従っていますが、ここではコンパイルしていません。

キャプチャした配信をコマンドラインで確認することもできます。

```sh
valkyr verify-webhook --secret "$SECRET" --signature "t=...,v1=..." --body-file body.json
```

## 再試行

ネットワークエラーと、`5xx` および `429` の応答は、指数バックオフで再試行されます。`retry_base_ms`、次にその 2 倍、と続き、最大 `max_attempts` 回です。それ以外の `4xx` の応答は最終的なものとして扱われます。2xx ですばやく応答し、時間のかかる処理はその後で行ってください。
