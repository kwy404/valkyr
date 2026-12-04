---
title: クライアント SDK
description: 任意のユーザーモードのクライアント SDK である valkyr-client。署名付きのセッションハートビート、ビルドの証明、いくつかの整合性ヒントと、送信内容のすべて。
---

`valkyr-client` は任意です。ゲームクライアントの中に組み込まれ、ユーザーモードで動き、管理者権限を必要とせず、何もインストールしません。サーバーが自分では測定できない 3 つのものをサーバーに提供します。

1. **署名付きのセッション。** セッションごとに新しい Ed25519 鍵を使い、スケジュールに従ってローテーションし、サーバーのノンスに応答するので、ハートビートを偽造したり再送したりできません。
2. **ビルドの証明。** ゲームのビルドのハッシュと、ゲーム自身のファイル全体に対する 1 つのルートハッシュを、許可したビルドと照合します。
3. **整合性のヒント。** デバッガーのアタッチ、ハードウェアブレークポイント、プリロードされたライブラリ、実時間の時計の飛び、メモリ上でのゲームのコードセクションの変化。

サーバーがこれをサーバー自身の証拠以上に信頼することはありません。クライアントの信号は `client.*` フラグとして入り、それだけで組み立てた判定は `review` 止まりです。

## ハンドシェイク

クライアントが hello を送り、サーバーがチャレンジで応え、クライアントが署名付きハートビートを送り、サーバーがそれを検証して問題を報告します。実際のゲームでは、JSON はあなた自身のネットワーク経路でゲームサーバーに届き、ゲームサーバーがそれを valkyr-server に中継します (`POST /v1/sessions` と `POST /v1/sessions/{session_id}/heartbeat`)。

@include crates/valkyr-client/examples/heartbeat.rs lines=14-82 title=heartbeat.rs lang=rust

`cargo run -p valkyr-client --example heartbeat` で実行できます。

## 送信される内容のすべて

この表はクレートのドキュメントの一部で、記述どおりにここへ取り込んでいます。

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=valkyr-client/src/lib.rs lang=text

これ以外は何も収集しません。ハードウェア識別子、ユーザー名、プロセスの一覧、マニフェスト外のファイルの一覧、スクリーンショットは収集しません。[プライバシー](doc:privacy)をご覧ください。

## セッションの設定

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## 他の言語から

C ABI は同じクライアントセッション (`valkyr_client_new`、`valkyr_client_hello_json`、`valkyr_client_handle_challenge_json`、`valkyr_client_heartbeat_json`) とマニフェストのヘルパーを公開しています。[C](doc:sdk-c)、[C++](doc:sdk-cpp)、[C#](doc:sdk-csharp) のページをご覧ください。
