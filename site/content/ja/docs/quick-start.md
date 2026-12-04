---
title: クイックスタート
description: valkyr をインストールし、生成した設定でサーバーを起動し、最初のイベントを送って判定を読むまで、およそ 5 分で進めます。
---

## 1. インストール

どれか 1 つを選んでください。どの方法でも、`valkyr` と `valkyr-server` の 2 つのプログラムと C ライブラリが手に入ります。

- **セットアップアプリ。** [最新リリース](https://github.com/kwy404/valkyr/releases/latest)からお使いの OS 向けの `valkyr-setup` をダウンロードします。管理者権限なしで現在のユーザーにだけインストールし、すべてのファイルを署名付きマニフェストと照合します。
- **ネイティブパッケージ。** Windows では MSI、macOS では pkg または dmg、Linux では AppImage、deb、rpm です。[ダウンロード](home:#download)をご覧ください。
- **アーカイブ。** ターゲットごとの zip または tar.gz で、サーバーや CI 向けです。
- **コンテナ。** `docker pull ghcr.io/kwy404/valkyr-server:latest`。
- **ソースから。** リポジトリをチェックアウトして `cargo build --release -p valkyr-server` を実行します。

ダウンロードしたファイルは、同じリリースの `SHA256SUMS` で確認してください。

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

## 2. 設定を書き出してサーバーを起動する

@include site/snippets/quickstart.sh title=terminal lang=bash

`valkyr init` は、新しいランダムな API キーを含むコメント付きの `valkyr.toml` を書き出します。ゲームサーバー用 (`ingest`)、読み取り用、陪審員用、モデレーション用、管理者用のキーが 1 つずつです。このファイルは非公開にしてください。

ヘルスチェックのエンドポイントにはキーが不要です。

```json
{"status":"ok"}
```

## 3. ゲームサーバーからイベントを送る

ゲームサーバーは、マッチのイベントをバッチで POST します。`valkyr.toml` の `ingest` キーを使います。

```sh
curl -s http://127.0.0.1:7420/v1/matches/m1/events \
  -H "Authorization: Bearer $VALKYR_INGEST_KEY" \
  -H "Content-Type: application/json" \
  -d '{"events":[{"type":"frame","player":7,"seq":1,"client_time_ms":0,"server_time_ms":30,"position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,"on_ground":true,"jump":false}]}'
```

レスポンスには、そのバッチで生じた判定が列挙されます。各判定には、ルール、1 行の要約、観測値と上限を含む証拠、プレイヤーの信頼度、推奨アクションが含まれます。

::: tip ブリッジを使う
既存のゲームなら、これを自分で書く必要はありません。「ゲーム」セクションからお使いのプラットフォーム向けのブリッジをインストールすれば、イベントの送信とアクションの適用を代わりに行います。
:::

## 4. valkyr の判断を読む

```sh
curl -s http://127.0.0.1:7420/v1/players/7/trust    -H "Authorization: Bearer $VALKYR_READ_KEY"
curl -s http://127.0.0.1:7420/v1/players/7/verdicts -H "Authorization: Bearer $VALKYR_READ_KEY"
```

ブリッジは `GET /v1/actions` をポーリングして、どのプレイヤーに警告、キック、BAN をするべきかを知ります。同じ決定を [Webhook](doc:webhooks) で受け取ることもできます。

## 5. 処分はゆっくり有効にする

まずは記録だけにしてください。数日間判定を見守り、モデレーターが見ているものと比べてから、ブリッジに `kick` を、その後で `restrict` を実行させます。永久 BAN は、[`engine.trust.policy`](doc:configuration#trust-and-policy) でしきい値を設定しない限りオフのままです。

## ゲームなしで試す

シミュレーターは、正規プレイヤーとチーターを含むマッチを丸ごと実行し、レポートを表示します。

```sh
valkyr simulate --seed 1 --matches 20
```
