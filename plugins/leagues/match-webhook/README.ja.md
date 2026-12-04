<p align="center"><img src="../../docs/art/headers/league-webhook.svg" alt="Private leagues and tournaments" width="100%"></p>

# Valkyr: Private leagues and tournaments

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

試合サーバーから小さなJSONイベントをPOSTします。リーグの試合ごとにValkyrマッチを保持し、大会モードでロースターを確認し、判定を管理WebhookとDiscordへ転送します。

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> 方式: webhook adapter (Node, zero dependencies)  
<img src="../../docs/art/icons/cat-league.svg" width="20" height="20" alt=""> カテゴリ: リーグと大会  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルでテスト成功**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/match-webhook`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine your match servers can reach`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `league.example.json copied to league.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- Node.js 18 以降

## インストール

1. このリポジトリから `leagues/match-webhook` フォルダーを取得します（またはビルド: `npm test`）。
2. `leagues/match-webhook` をサーバーの `any machine your match servers can reach` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `league.example.json copied to league.json` を生成します。
4. `league.example.json copied to league.json` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`league.example.json copied to league.json`

| オプション | 既定値 | 意味 |
|---|---|---|
| `listen.host / listen.port` | `127.0.0.1 / 7430` | アダプターの待ち受け先。試合サーバーがリモートならTLSプロキシを置きます。 |
| `valkyr.*` | `see table above` | 接続オプション（base_url, api_key, signing_secret, min_action, enforce, frame_hz）。 |
| `hook_secret` | `(empty)` | 設定すると /hook/<matchId> へのPOSTにValkyr-Signatureと同じ方式の X-League-Signature が必要。 |
| `actions_webhook` | `(empty)` | 試合サーバーの管理エンドポイント。kick/restrict/banで {match, player, action, reason, enforce} を受信。 |
| `discord_webhook / locale` | `(empty) / pt` | 判定、ロースター違反、試合終了のDiscord通知。言語: pt, en, es, ja。 |
| `tournament.enabled / rosters / lock_roster / forfeit_on_ban` | `false` | 大会モード: 試合ごとの選手リスト（別人が参加すると通知）、BAN判定後の不戦敗追跡（任意）。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> レート制限付きの移動ティック
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> 発射・命中・ダメージ
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> キルとデス
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> 経済とインベントリの変化
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> スパム検出用チャット量（本文は送信しません）
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Pingとパケットロス
- <img src="../../docs/art/icons/event-roster.svg" width="20" height="20" alt=""> 大会ロースターと試合ライフサイクル
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Discord Webhook通知（既定はポルトガル語）

## 判定アクション

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: 記録
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: レビュー用にフラグ
- <img src="../../docs/art/icons/action-kick.svg" width="20" height="20" alt=""> `kick`: キック
- <img src="../../docs/art/icons/action-restrict.svg" width="20" height="20" alt=""> `restrict`: 期限付きBAN
- <img src="../../docs/art/icons/action-ban.svg" width="20" height="20" alt=""> `ban`: BAN（allow_ban有効時のみ、無効ならキック）

## 動作確認

1. 起動時にサーバーコンソールへ `[Valkyr]` 行が出ることを確認します。
2. テストアカウントで参加して動き回り、`GET <base_url>/v1/health` が応答し、設定のmatch idが受理イベントとともにValkyrサーバーログに現れることを確認します。
3. ログで見た判定が期待どおりになってから `enforce` を有効にします。

## よくある問題

- **Valkyrに何も届かない** `base_url`（ゲームサーバーから到達可能で末尾スラッシュなし）とValkyrサーバーの稼働を確認し、ゲームのコンソールで失敗リクエストを探します。
- **HTTP 401/403** `api_key` がValkyrサーバーの取り込みキーと一致しないか、`signing_secret` がサーバーと異なります。空白なしで再コピーしてください。
- **しばらくすると署名が拒否される** サーバー時計がValkyrサーバーと5分以上ずれています。両方でNTP時刻同期を有効にしてください。
- **判定はログに出るが誰もキックされない** `enforce` が無効（既定）か、判定が `min_action` 未満です。ログを確認してから `enforce` を有効にします。
- **BAN判定でキックだけされた** 安全な既定値 `allow_ban=false` の動作です。エンジンを信頃できるようになったら `allow_ban=true` にします。
- **プラグインが読み込まれない** 上記の前提条件（ローダーとゲームのバージョン）を確認し、コンソールの最初のエラーを読んで不足している依存関係を特定します。
- **イベントが多い、CPU負荷が高い** `frame_hz`（4で十分）を下げるか `batch_size` を上げます。キューは上限付きで、ゲームを遅くせず古いイベントから破棄します。

## 制限

- enforceを有効にするまで判定はログのみ（既定は無効）。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルでテスト成功
