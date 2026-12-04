---
title: C++ と Unreal Engine
description: C ABI を包むヘッダーオンリーの C++17 ラッパー valkyr.hpp と、Unreal Engine の専用サーバーから呼び出す際の注意点。
---

`bindings/cpp/valkyr.hpp` は、`valkyr.h` を包むヘッダーオンリーの C++17 ラッパーです。

- `valkyr::Engine`、`valkyr::ClientSession`、`valkyr::ProtectedI64`、`valkyr::ProtectedF64` は、C のハンドルを所有するムーブ専用の RAII オブジェクトです。
- 入出力の文字列は `std::string` です。ライブラリの文字列はコピーされ、解放も自動で行われます。
- 例外は使いません。失敗すると `std::nullopt`、`false`、または負の `VALKYR_ERR_*` コードを返し、`valkyr::last_error()` でメッセージを取得できます。そのため、例外を無効にしてビルドする Unreal でも使えます。

## 例

@include bindings/cpp/example.cpp lines=18-44 title=example.cpp lang=cpp

ビルド方法:

```sh
# Windows (x64 Native Tools prompt)
cl /std:c++17 /EHsc /I ..\..\crates\valkyr-ffi\include /I . example.cpp ..\..\target\release\valkyr_ffi.dll.lib
# Linux
g++ -std=c++17 -I../../crates/valkyr-ffi/include -I. example.cpp ../../target/release/libvalkyr_ffi.a -lpthread -ldl -lm -o example_cpp
```

::: note 現状
ラッパーと例は MSVC (`/std:c++17 /W4 /WX`) でコンパイルでき、`cargo test -p valkyr-ffi --test c_examples` で実行されます。以下の Unreal に関する注意点は、Unreal のプロジェクト内ではビルドしていません。
:::

## Unreal Engine

検出は専用サーバーで行うものです。マッチごとに 1 つの `valkyr::Engine` を、たとえば `AGameModeBase` のサブクラスで作成し、次の場所から入力します。

- クライアントの移動を受け取るサーバー RPC。ムーブメントコンポーネントが検証した後で、プレイヤーごと、サーバーティックごとに 1 つの `frame` を送ります。
- サーバー側の武器のコード。受け入れた射撃ごとに 1 つの `shot` を送ります。
- `RestartPlayer` または `HandleStartingNewPlayer`。チームを含む `spawn` イベントを送ります。

コードは `GetNetMode() == NM_DedicatedServer` か `HasAuthority()` で保護し、クライアントのビルドにエンジンを含めないでください。

### 単位と軸

Unreal はセンチメートル単位で Z が上、ヨー 0 は +X 方向です。valkyr はメートル単位で Y が上、ヨー 0 は +Z 方向、90 は +X 方向です。

@include bindings/cpp/README.md lines=52-56 title=mapping lang=text

`valkyr::from_unreal_cm`、`valkyr::yaw_from_unreal`、`valkyr::pitch_from_unreal` がこの変換を実装しています。

### リンク

@include bindings/cpp/README.md lines=71-97 title=YourGame.Build.cs lang=csharp

`PublicDelayLoadDLLs` を使う場合は、最初の呼び出しの前に DLL を読み込んでください。たとえばモジュールの `StartupModule` で `FPlatformProcess::GetDllHandle` を使います。
