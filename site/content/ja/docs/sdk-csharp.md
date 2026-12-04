---
title: C# と Unity
description: .NET と Unity 向けの単一ファイルの P/Invoke ラッパー Valkyr.cs と、Unity の専用サーバー向けの MonoBehaviour の例。
---

`bindings/csharp/Valkyr.cs` は、`valkyr.h` を包む単一ファイルの P/Invoke ラッパーです。

- `Engine`、`ClientSession`、`ProtectedLong`、`ProtectedDouble` はそれぞれ `SafeHandle` を所有し、`Dispose` でネイティブオブジェクトを解放します。ファイナライザーが予備の役割を果たします。
- エラーはライブラリのメッセージ付きで `ValkyrException` をスローします。
- 文字列は UTF-8 として手動でマーシャリングするので、.NET Framework、.NET、Mono で同じように動作します。
- 生のエントリポイントを使いたい場合は `Native` で公開しています。

Unity のコンパイラーが受け付けるよう、C# 7.3 の範囲で書いています。

::: note 現状
`Valkyr.cs` は Roslyn コンパイラーで .NET Framework 4.8.1 向けにコンパイルし、スモークテストに合格しています。以下の Unity の例は `UnityEngine` が必要なため、ここではコンパイルしていません。
:::

## Unity の専用サーバー

`Valkyr.cs` と例を `Assets/` に、ネイティブライブラリを `Assets/Plugins/x86_64/` に置きます (Windows では `valkyr_ffi.dll`、Linux サーバーでは `libvalkyr_ffi.so`)。入力するのは、サーバーが所有しているか検証した状態だけにしてください。

@include bindings/csharp/ValkyrServerExample.cs lines=41-75 title=ValkyrServerExample.cs lang=csharp

Unity はもともとメートル単位で Y が上であり、オイラー角のヨーも valkyr と一致します (0 が +Z 方向、90 が +X 方向)。違うのはピッチの符号だけです。Unity のオイラー角 x は下を向くと正になります。`Coords.PitchFromUnityEulerX` がこれを変換します。

## スモークテスト

```sh
cargo build -p valkyr-ffi
csc -nologo -platform:x64 -out:SmokeTest.exe Valkyr.cs tests/SmokeTest.cs
copy ..\..\target\debug\valkyr_ffi.dll .
SmokeTest.exe
```

## ネイティブコードを使わない場合

ゲームサーバーにネイティブライブラリを読み込みたくない場合は、[Godot ブリッジ](doc:sdk-godot)と同じように、隣で `valkyr-server` を動かして HTTP でイベントを POST してください。連携プロジェクトにある .NET SDK がこの API をラップしています。
