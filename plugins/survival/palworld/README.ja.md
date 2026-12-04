<p align="center"><img src="../../docs/art/headers/palworld.svg" alt="Palworld" width="100%"></p>

# Valkyr: Palworld

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

専用サーバーの公式REST APIを使用。位置、Ping、レベルを毎秒取得し、同じAPIでキック・BAN。ゲームファイルは変更しません。

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> 方式: poller using the official REST API (no mod)  
<img src="../../docs/art/icons/cat-survival.svg" width="20" height="20" alt=""> カテゴリ: サバイバルゲーム  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルでテスト成功**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `survival/palworld`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can reach the REST port (keep it private)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `palworld.example.json copied to palworld.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- Palworld dedicated server with RESTAPIEnabled=True and an AdminPassword
- Python 3.8 以降

## インストール

1. このリポジトリから `survival/palworld` フォルダーを取得します（またはビルド: `python -m unittest discover -s tests`）。
2. `survival/palworld` をサーバーの `any machine that can reach the REST port (keep it private)` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `palworld.example.json copied to palworld.json` を生成します。
4. `palworld.example.json copied to palworld.json` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`palworld.example.json copied to palworld.json`

| オプション | 既定値 | 意味 |
|---|---|---|
| `palworld.host / port` | `127.0.0.1 / 8212` | 専用サーバーのREST API（PalWorldSettings.iniのRESTAPIPort）。公開インターネットに出さないでください。 |
| `palworld.admin_password` | `(required)` | サーバーのAdminPassword（HTTP Basic認証、ユーザーadmin）。 |
| `poll_seconds` | `1` | プレイヤーリストを取得する間隔（秒）。 |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> レート制限付きの移動ティック
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> 経済とインベントリの変化
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Pingとパケットロス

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

- サーバー側のみ。プレイヤーのマシンへのインストールや読み取りはありません。
- ここではサーバーがエイムや射撃を公開しないため、移動・参加・経済のみ。
- ここでは射撃がサーバーへ報告されないため、エイムボット系検出に入力がありません。
- enforceを有効にするまで判定はログのみ（既定は無効）。
- 導入前に、ゲームの最新の利用規約（サーバー側MODについて）を確認してください。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルでテスト成功
