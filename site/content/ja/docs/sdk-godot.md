---
title: Godot
description: Godot 4 のヘッドレスサーバーで動き、HTTP で valkyr-server と通信するプレーンな GDScript のブリッジ valkyr_bridge.gd。
---

`bindings/godot/valkyr_bridge.gd` は、Godot 4 の専用サーバー (ヘッドレスエクスポート) 向けのプレーンな GDScript です。隣で動く `valkyr-server` と HTTP で通信します。

- イベントはキューに入れられ、`POST /v1/matches/{match_id}/events` にバッチで送られます。
- 処分のアクションは `GET /v1/actions` からポーリングされ、`action_received(player, action, reason)` シグナルとして発行されます。
- `end_match()` でマッチを終了します。

プラットフォームごとのネイティブビルドは不要で、検出は別プロセスに置かれるので、ゲームサーバーがクラッシュしても巻き込まれません。

::: warn 未テスト
ブリッジを書いた環境では Godot を利用できなかったため、このスクリプトはまだ実行していません。報告や修正を歓迎します。
:::

## 使い方

1. 同じマシンで、`ingest` ロールを持つ API キーを使って `valkyr-server` を起動します。
2. `valkyr_bridge.gd` をサーバーシーンのノードに追加するか、自動読み込みとして登録し、`server_url`、`api_key`、`match_id` を設定します。
3. フレームを報告し、アクションに対応します。

@include bindings/godot/README.md fence=gdscript title=server.gd lang=gdscript

## 座標

Godot は valkyr と同じくメートル単位で Y が上ですが、`rotation.y = 0` のノードは -Z 方向を向き、valkyr のヨー 0 は +Z 方向を向きます。ブリッジが変換します。valkyr のヨーは `rad_to_deg(rotation.y) + 180` を -180 から 180 の範囲に折り返したもので、ピッチは `rad_to_deg(camera.rotation.x)` です。位置はそのまま渡します。

## ブリッジ

@include bindings/godot/valkyr_bridge.gd title=valkyr_bridge.gd lang=gdscript
