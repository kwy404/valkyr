---
title: C
description: valkyr の C ABI。valkyr.h、ライブラリのビルド、エンジンとクライアントセッションの呼び出し、エラー処理、メモリの所有権。
---

C のインターフェースは `crates/valkyr-ffi/include/valkyr.h` で、`valkyr-ffi` クレートが実装しています。C++、C#、Godot のバインディングと、C FFI を持つあらゆる言語の土台です。

## ライブラリをビルドする

```sh
cargo build -p valkyr-ffi --release
```

| プラットフォーム | 動的 | 静的 |
|---|---|---|
| Windows (MSVC) | `valkyr_ffi.dll` と `valkyr_ffi.dll.lib` | `valkyr_ffi.lib` と、`valkyr.h` に記載のシステムライブラリ |
| Linux | `libvalkyr_ffi.so` | `libvalkyr_ffi.a` と `-lpthread -ldl -lm` |
| macOS | `libvalkyr_ffi.dylib` | `libvalkyr_ffi.a` |

リリースのアーカイブとインストーラーには、ライブラリとヘッダーがすでに含まれています。

## 例

専用サーバーが 20 m/s で移動するプレイヤーを入力し、最初の判定とプレイヤーの信頼度を表示します。

@include bindings/c/example.c lines=23-94 title=example.c lang=c

テストスイートがこのファイルをコンパイルして実行しています (`cargo test -p valkyr-ffi --test c_examples`)。

## ABI のルール

- **エラーでクラッシュすることはありません。** 関数は `NULL` か負の `VALKYR_ERR_*` コードを返し、`valkyr_last_error()` で呼び出し元スレッドのメッセージを取得できます。
- **受け取った文字列は解放してください。** `valkyr_string_free` を使います。渡した文字列は、その呼び出しの間だけ借用されます。
- **ハンドルはスレッドセーフではありません。** スレッドごとに 1 つのエンジンを使うか、独自のロックで保護してください。
- **ABI バージョン。** 例と同じように、起動時に `valkyr_abi_version()` と `VALKYR_ABI_VERSION` を比較してください。

## 主なエントリポイント

| 関数 | 用途 |
|---|---|
| `valkyr_engine_new`、`valkyr_engine_free` | JSON の設定 (既定値なら `NULL`) からエンジンを作成し、解放します。 |
| `valkyr_engine_set_world_json` | 視線判定用のコライダー。 |
| `valkyr_engine_frame`、`valkyr_engine_shot` | 最も頻繁な 2 つのイベント向けの高速パス。 |
| `valkyr_engine_ingest_json` | 任意のイベントを JSON で。 |
| `valkyr_engine_last_verdicts_json` | 直前の呼び出しの判定。 |
| `valkyr_engine_trust`、`valkyr_engine_trust_json`、`valkyr_engine_evidence_json` | プレイヤーの信頼度と証拠。 |
| `valkyr_engine_cull_json`、`valkyr_cull_json` | 視点に送ってよいエンティティ。 |
| `valkyr_engine_recording_start`、`valkyr_engine_recording_take_json` | 再生用にマッチを記録します。 |
| `valkyr_client_*` | [valkyr-client](doc:client-sdk) のクライアントセッション。 |
| `valkyr_manifest_*` | ファイルマニフェストの作成と検証。 |
