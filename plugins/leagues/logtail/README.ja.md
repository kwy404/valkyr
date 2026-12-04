<p align="center"><img src="../../docs/art/headers/quake3.svg" alt="Quake III Arena and ioquake3 mods" width="100%"></p>

# Valkyr: Quake III Arena and ioquake3 mods

[English](README.md) | [Português](README.pt.md) | [Español](README.es.md) | **日本語**

games.logを読み、接続・キル・チャットをイベント化してRCONで判定を適用。ゲーム側へのインストールは不要。

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> 方式: log tailer with RCON verdicts (preset quake3)  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> カテゴリ: Source/GoldSrcとクラシックシューター  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ステータス: **ローカルでテスト成功**

Also: ARK: Survival Evolved and Ascended.

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> 仕組み

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/logtail`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can read the log file`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `logtail.example.json copied to logtail.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## 前提条件

- 稼働中のValkyrサーバー（ゲームサーバーから到達できるホスト）。
- Python 3.8 以降
- g_log set to a file and an rconpassword on the game server

## インストール

1. このリポジトリから `leagues/logtail` フォルダーを取得します（またはビルド: `python -m unittest discover -s tests`）。
2. `leagues/logtail` をサーバーの `any machine that can read the log file` に配置します。
3. まずValkyrサーバー（`valkyr-server`）を起動しURLと取り込みキーを控えてから、ゲームサーバーを一度起動・再起動して `logtail.example.json copied to logtail.json` を生成します。
4. `logtail.example.json copied to logtail.json` を編集して `base_url` と `api_key`（署名を使う場合は `signing_secret` も）を設定します。最初の数日は `enforce` を無効のままにします。
5. ゲームサーバーを再起動（またはプラグインをリロード）して設定を反映します。

## 設定

`logtail.example.json copied to logtail.json`

| オプション | 既定値 | 意味 |
|---|---|---|
| `preset` | `quake3` | 組み込みルールとRCON方式: quake3 または ark。独自の `rules`（{regex, type}）も指定できます。 |
| `log_file` | `(required)` | 追跡するサーバーログ（ioquake3ではgames.log）。 |
| `rcon.host / port / password / kind` | `127.0.0.1 / 27960 / - / from preset` | 判定の適用先: quake（UDP）またはsource（TCP）RCON。コマンドテンプレート `kick`, `ban`。 |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban。 |

## Valkyrへ送信するイベント

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> 安定したアカウントIDでの参加・退出
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> キルとデス
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> スパム検出用チャット量（本文は送信しません）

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
- サーバーログとRCONで動作します。位置やエイムはなく、ログに出る情報のみ。
- enforceを有効にするまで判定はログのみ（既定は無効）。

## ステータス

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> ローカルでテスト成功
