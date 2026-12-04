<p align="center"><img src="../../docs/art/headers/valkyr-store.svg" alt="Node store (Kastor ORM)" width="100%"></p>

# Valkyr: Node store (Kastor ORM)

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

Node SDK用の任意のストア。BANキャッシュ、信頼度キャッシュ、オフラインキューをKastorスキーマと読みやすいマイグレーションで提供します。データベースがない場合は明確なログとともにメモリに切り替わります。

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> 方式: npm package, optional Kastor ORM backend  
<img src="../../docs/art/icons/cat-sdk.svg" width="20" height="20" alt=""> カテゴリ: SDK  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルでテスト成功**

## Kastorを使用
保存には同じ作者のTypeScript製ORM [Kastor](https://github.com/kwy404/kastor)（npmの `kastor-orm` 0.2.0）を使い、素のTypeScriptスキーマと読みやすいSQLマイグレーションで定義します。任意機能です。

フレームワーク: `Kastor`, `MySQL`, `MariaDB`, `Postgres`, `SQLite`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `sdk/node-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `your project: npm install ./sdk/node-store`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `options object passed to createStore()`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- Node.js 18.18 以降
- kastor-orm 0.2.0 and a driver (mysql2, pg or better-sqlite3) only when you want a database

## インストール

1. このリポジトリから `sdk/node-store` フォルダーを取得します（またはビルド: `npm test`）。
2. `sdk/node-store` をサーバーの `your project: npm install ./sdk/node-store` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `options object passed to createStore()` を生成します。
4. `options object passed to createStore()` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`options object passed to createStore()`

| オプション | 既定値 | 意味 |
|---|---|---|
| `url` | `(none)` | 接続文字列: mysql://、mariadb://、postgres://、sqlite:パス、またはoxmysql形式。空ならメモリのみ。 |
| `adapter` | `(none)` | 自作のKastorアダプター。urlより優先。 |
| `migrate` | `true` | 起動時に同梱のSQLマイグレーションを適用。 |
| `maxQueueRows` | `2000` | キューのバッチ上限。古いものから破棄。 |
| `queueTtlMs` | `600000` | これより古いバッチは再送せず破棄。 |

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

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルでテスト成功
