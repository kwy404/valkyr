---
title: HTTP API
description: valkyr-server の v1 HTTP API。docs/openapi.json から生成し、すべてのエンドポイントのロール、フィールド、レスポンス、そのまま使える例を掲載しています。
---

valkyr-server は、既定では `127.0.0.1:7420` で HTTP 上の JSON をやり取りします。`/v1/health` 以外のすべてのリクエストには `Authorization: Bearer <key>` が必要で、各キーにはロールがあります ([設定](doc:configuration#api-keys)を参照)。以下のリファレンスは `docs/openapi.json` から生成しており、このファイルはサーバーのテストスイートが実際のルートと照合しています。

::: note 規約
プレイヤーは、ゲームが決める数値の ID です。時間はミリ秒です。書き込みは `Idempotency-Key` ヘッダーを受け付けるので、再試行したリクエストは 1 回だけ適用されます。エラーは安定したコードとともに `{"error": {"code": "...", "message": "..."}}` の形で返り、レート制限に達したときは `Retry-After` ヘッダーが付きます。
:::

## コマンドライン

同じバイナリで、動作中のサーバーに対してレビュー作業を行えます。

@gen cli

@gen api
