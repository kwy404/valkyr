<p align="center"><img src="../../docs/art/headers/amxx.svg" alt="Counter-Strike 1.6 and GoldSrc mods (AMX Mod X)" width="100%"></p>

# Valkyr: Counter-Strike 1.6 and GoldSrc mods (AMX Mod X)

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

CS 1.6、Condition Zero、HLDM、DoD、TFC向けプラグイン。移動、ダメージ、キル、チャットを送り、キック・BAN判定を適用。

<img src="../../docs/art/icons/platform-pawn.svg" width="20" height="20" alt=""> 方式: AMXX plugin, grip HTTP module  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> カテゴリ: Source/GoldSrcとクラシックシューター  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **実サーバーでは未検証（CIジョブ設定済み）**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `source/amxx`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `addons/amxmodx/plugins/ (add the name to plugins.ini)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `addons/amxmodx/configs/valkyr.cfg`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- AMX Mod X 1.9 以降
- grip module 有効 in modules.ini
- ReHLDS or HLDS with Ham Sandwich

## インストール

1. このリポジトリから `source/amxx` フォルダーを取得します（またはビルド: `amxxpc valkyr.sma`）。
2. `source/amxx/scripting/valkyr.sma (compiled to valkyr.amxx)` をサーバーの `addons/amxmodx/plugins/ (add the name to plugins.ini)` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `addons/amxmodx/configs/valkyr.cfg` を生成します。
4. `addons/amxmodx/configs/valkyr.cfg` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`addons/amxmodx/configs/valkyr.cfg`

| オプション | 既定値 | 意味 |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Valkyrサーバーのアドレス。 |
| `api_key` | `change-me` | Valkyrサーバーの取り込みキー（Bearer）。 |
| `match_id` | `default` | このサーバーが報告するValkyrマッチ名。サーバーまたはラウンドごとに1つ。 |
| `frame_hz` | `4` | プレイヤーあたり毎秒の移動ティック数。 |
| `min_action` | `review` | 実行する最も低い判定アクション: log, review, shadow_queue, kick, restrict, ban。 |
| `enforce` | `false` | false: ログと管理者への通知のみ。true: キックとBANを実行。 |
| `allow_ban` | `false` | false: BAN判定はキックになります。true: BANします。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> レート制限付きの移動ティック
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> 発射・命中・ダメージ
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> キルとデス
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> スパム検出用チャット量（本文は送信しません）
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Pingとパケットロス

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
- **判定はログに出るが誰もキックされない** `enforce` が無効（既定）か、判定が `min_action` 未満です。ログを確認してから `enforce` を有効にします。
- **BAN判定でキックだけされた** 安全な既定値 `allow_ban=false` の動作です。エンジンを信頃できるようになったら `allow_ban=true` にします。
- **プラグインが読み込まれない** 上記の前提条件（ローダーとゲームのバージョン）を確認し、コンソールの最初のエラーを読んで不足している依存関係を特定します。
- **イベントが多い、CPU負荷が高い** `frame_hz`（4で十分）を下げるか `batch_size` を上げます。キューは上限付きで、ゲームを遅くせず古いイベントから破棄します。

## 制限

- サーバー側のみ。プレイヤーのマシンへのインストールや読み取りはありません。
- このプラットフォームにはHMACがないためValkyr-Signatureは送りません。専用回線か署名リレーを使ってください。
- enforceを有効にするまで判定はログのみ（既定は無効）。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> 実サーバーでは未検証（CIジョブ設定済み）
