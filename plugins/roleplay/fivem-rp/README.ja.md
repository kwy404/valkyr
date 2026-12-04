<p align="center"><img src="../../docs/art/headers/fivem-rp.svg" alt="GTA V roleplay (FiveM)" width="100%"></p>

# Valkyr: GTA V roleplay (FiveM)

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

FiveMのロールプレイ向け総合保護スイート。ハニーポット付きイベントファイアウォール、エンティティ・状態チェック、ESX/QBCore/Qbox/ox_core/vRPの経済フック、txAdmin連携、ポルトガル語のDiscordアラート。

<img src="../../docs/art/icons/platform-lua.svg" width="20" height="20" alt=""> 方式: Lua resource with framework adapters  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> カテゴリ: ロールプレイ  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルで構文・コンパイル確認済み**

## Kastorを使用
保存には同じ作者のTypeScript製ORM [Kastor](https://github.com/kwy404/kastor)（npmの `kastor-orm` 0.2.0）を使い、素のTypeScriptスキーマと読みやすいSQLマイグレーションで定義します。任意機能です。

フレームワーク: `ESX`, `QBCore`, `Qbox`, `ox_core`, `vRP`, `vRPex`, `txAdmin`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp (add `ensure valkyr-rp` after your framework)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-rp/config.lua`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- FiveM server build 6000 以降
- One of ESX, QBCore, Qbox, ox_core, vRP, vRPex (or none: standalone)
- OneSync 有効

## インストール

1. このリポジトリから `roleplay/fivem-rp` フォルダーを取得します。
2. `roleplay/fivem-rp` をサーバーの `resources/[valkyr]/valkyr-rp (add 'ensure valkyr-rp' after your framework)` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `resources/[valkyr]/valkyr-rp/config.lua` を生成します。
4. `resources/[valkyr]/valkyr-rp/config.lua` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`resources/[valkyr]/valkyr-rp/config.lua`

| オプション | 既定値 | 意味 |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Valkyrサーバーのアドレス。 |
| `api_key` | `change-me` | Valkyrサーバーの取り込みキー（Bearer）。 |
| `signing_secret` | `(empty)` | 設定すると全リクエストにValkyr-Signature（HMAC-SHA256）ヘッダーが付きます。 |
| `match_id` | `default` | このサーバーが報告するValkyrマッチ名。サーバーまたはラウンドごとに1つ。 |
| `batch_size` | `50` | 1リクエストあたりのイベント数。 |
| `flush_interval_ms` | `500` | 部分バッチを送るまでの最大待機時間。 |
| `frame_hz` | `4` | プレイヤーあたり毎秒の移動ティック数。 |
| `max_events_per_second` | `60` | 移動以外のイベントのプレイヤーごとの上限。 |
| `max_queue` | `5000` | 上限付きキュー。満杯時は古いイベントを破棄しカウントします。 |
| `max_attempts` | `5` | ネットワークエラー・429・5xxの再試行回数（他の4xxは再試行しません）。 |
| `retry_base_ms` | `500` | 最初の再試行間隔。試行ごとに2倍になります。 |
| `timeout_ms` | `5000` | HTTPタイムアウト。 |
| `poll_interval_ms` | `2000` | 判定アクションフィードのポーリング間隔。 |
| `min_action` | `review` | 実行する最も低い判定アクション: log, review, shadow_queue, kick, restrict, ban。 |
| `enforce` | `false` | false: ログと管理者への通知のみ。true: キックとBANを実行。 |
| `allow_ban` | `false` | false: BAN判定はキックになります。true: BANします。 |
| `restrict_minutes` | `1440` | restrict判定の期限付きBANの長さ（分）。 |
| `ping_warn_ms` | `250` | これを超えるPingは接続品質シグナルとして報告されます。 |
| `locale` | `pt` | アラートとゲーム内メッセージの言語: pt, en, es。 |
| `framework` | `auto` | フレームワークアダプター: autoは稼働中のものを検出、名前で強制も可能。 |
| `valkyr.*` | `see table above` | SDK表と同じ接続・送信オプション（URL、キー、署名、バッチ、再試行、ポーリング）。 |
| `local_enforce` | `false` | 強いローカル検出（ハニーポット、禁止モデル）でValkyr判定前にキックを実行。 |
| `discord.webhook` | `(empty)` | アラート用Discord Webhook URL。空ならDiscord無効。 |
| `firewall.events` | `{}` | イベントごとのルール（引数スキーマ、頻度、クールダウン、距離、許可ロール）。例は設定参照。 |
| `firewall.honeypots` | `list` | 正常なクライアントが呼ばないイベント名。1回で強いシグナル。 |
| `state.blacklist` | `lists` | 禁止する車両・オブジェクト・ペッド・武器・爆発の種類やモデル。 |
| `economy.*` | `sane caps` | イベントごと・毎分の獲得上限、職業ごとの報酬上限、アイテム頻度・数の制限、禁止アイテム。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> レート制限付きの移動ティック
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> 発射・命中・ダメージ
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> キルとデス
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> スパム検出用チャット量（本文は送信しません）
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Pingとパケットロス
- <img src="../../docs/art/icons/event-firewall.svg" width="20" height="20" alt=""> サーバーイベントファイアウォール（スキーマ、頻度制限、距離チェック、拒否ログ）
- <img src="../../docs/art/icons/event-honeypot.svg" width="20" height="20" alt=""> 正常なクライアントは呼ばないハニーポットイベント
- <img src="../../docs/art/icons/event-rp_economy.svg" width="20" height="20" alt=""> 現金・銀行・アイテム・職業報酬・車両のフック（複製、注入、不可能な報酬）
- <img src="../../docs/art/icons/event-state.svg" width="20" height="20" alt=""> 状態チェック（テレポート、ノークリップ、ゴッドモード、体力とアーマー、観戦）
- <img src="../../docs/art/icons/event-entities.svg" width="20" height="20" alt=""> エンティティチェック（スポーン上限、爆発、火置、禁止モデル、未所持武器）
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Discord Webhook通知（既定はポルトガル語）
- <img src="../../docs/art/icons/event-txadmin.svg" width="20" height="20" alt=""> txAdminのBAN・警告のミラーリング

## 判定アクション

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: 記録
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: レビュー用にフラグ
- <img src="../../docs/art/icons/action-shadow_queue.svg" width="20" height="20" alt=""> `shadow_queue`: シャドウキュー（タグ付けまたは別バケットへ移動）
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

- サーバー側のみ。プレイヤーのマシンへのインストールや読み取りはありません。
- メインリポジトリの基本fivem統合を置き換えます。同じサーバーで両方を動かさないでください。
- 他リソースのイベントは監視のみでブロックできません。キャンセルを確認しないハンドラは実行されます。
- txAdminにはリソース向けの公開BAN APIがありません。BANと警告はDiscordへミラーし、ここでのBANは独自リストを使います。
- vRP/vRPexには所持金変更の安定したイベントがないため、残高をポーリングしてフックイベントと照合します。
- サーバーが接地を報告できないため、浮遊型ノークリップ検出は無効です。
- enforceを有効にするまで判定はログのみ（既定は無効）。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルで構文・コンパイル確認済み
