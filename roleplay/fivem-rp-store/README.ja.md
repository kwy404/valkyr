<p align="center"><img src="../../docs/art/headers/fivem-rp-store.svg" alt="GTA V roleplay database (FiveM, ESX, QBCore, vRP)" width="100%"></p>

# Valkyr: GTA V roleplay database (FiveM, ESX, QBCore, vRP)

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

fivem-rp用の任意の補助リソース。BANキャッシュと信頼度キャッシュを、サーバーが既に使っているデータベース（oxmysqlのConVar経由のMySQLまたはMariaDB）に保存し、読みやすいSQLマイグレーションを備えます。なくてもデータベースがなくても、fivem-rpは従来通り動作します。

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> 方式: Optional JS resource using the Kastor ORM  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> カテゴリ: ロールプレイ  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルで構文・コンパイル確認済み**

## Kastorを使用
保存には同じ作者のTypeScript製ORM [Kastor](https://github.com/kwy404/kastor)（npmの `kastor-orm` 0.2.0）を使い、素のTypeScriptスキーマと読みやすいSQLマイグレーションで定義します。任意機能です。

フレームワーク: `ESX`, `QBCore`, `vRP`, `MySQL`, `MariaDB`, `Kastor`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-store (add `ensure valkyr-store` before `ensure valkyr-rp`, then run `npm install` inside the folder)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- FiveM server build 6000 以降
- valkyr-rp (fivem-rp) installed
- Node 22 runtime (FiveM node_version 22)
- A MySQL or MariaDB database is optional

## インストール

1. このリポジトリから `roleplay/fivem-rp-store` フォルダーを取得します。
2. `roleplay/fivem-rp-store` をサーバーの `resources/[valkyr]/valkyr-store (add 'ensure valkyr-store' before 'ensure valkyr-rp', then run 'npm install' inside the folder)` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)` を生成します。
4. `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`

| オプション | 既定値 | 意味 |
|---|---|---|
| `valkyr_store_url` | `(mysql_connection_string)` | ストアの接続文字列。空ならoxmysqlのConVar mysql_connection_string（どちらの形式も可）を使用。 |
| `exports` | `AddBan, PeekBan, ActiveBan, RemoveBan, SaveTrust, GetTrust, QueuePush, QueueTake, QueueDone` | valkyr-storeのサーバーエクスポート。リソースが起動中ならfivem-rpが呼び出し、なければ無視します。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> キルとデス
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
- **しばらくすると署名が拒否される** サーバー時計がValkyrサーバーと5分以上ずれています。両方でNTP時刻同期を有効にしてください。
- **判定はログに出るが誰もキックされない** `enforce` が無効（既定）か、判定が `min_action` 未満です。ログを確認してから `enforce` を有効にします。
- **BAN判定でキックだけされた** 安全な既定値 `allow_ban=false` の動作です。エンジンを信頃できるようになったら `allow_ban=true` にします。
- **プラグインが読み込まれない** 上記の前提条件（ローダーとゲームのバージョン）を確認し、コンソールの最初のエラーを読んで不足している依存関係を特定します。
- **イベントが多い、CPU負荷が高い** `frame_hz`（4で十分）を下げるか `batch_size` を上げます。キューは上限付きで、ゲームを遅くせず古いイベントから破棄します。

## 制限

- SQLiteは実データベースでテスト済みです。MySQL、MariaDB、Postgresのアダプターとマイグレーションは生成・確認済みですが、実サーバーでは実行していません。
- オフラインキューはSDK経由でNodeコードから使えます。fivem-rpのLuaクライアントは使わず、BANと信頼度のキャッシュのみ連携します。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルで構文・コンパイル確認済み
