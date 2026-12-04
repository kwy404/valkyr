[English](README.md) | [Portugues](README.pt.md) | [Espanol](README.es.md) | **[日本語](README.ja.md)**

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img src="assets/banner-light.svg" alt="valkyr: あらゆるゲームのためのオープンなアンチチート。サーバーが主役。クライアント層とカーネル層は任意です。" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/kwy404/valkyr/actions/workflows/ci.yml"><img src="https://github.com/kwy404/valkyr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/valkyr-core"><img src="https://img.shields.io/crates/v/valkyr-core.svg" alt="crates.io valkyr-core"></a>
  <a href="https://docs.rs/valkyr-core"><img src="https://img.shields.io/docsrs/valkyr-core" alt="docs.rs"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="ライセンス: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/MSRV-1.87-orange.svg" alt="MSRV 1.87">
</p>

**valkyr は、Rust で書かれたマルチプレイヤーゲーム向けのオープンソースのアンチチートです。** サーバー側でチートを検出します。ゲームサーバーがマッチの中ですでに起きていること (移動、射撃、アビリティ、経済、アイテム) をストリーミングすると、valkyr は物理チェック、エイムの鑑識、小さな機械学習のエイムモデル、ベイズ的な信頼度スコアから組み立てた、説明可能な判定を返します。動作はユーザーモードのみで、カーネルドライバーも、ブート時のコンポーネントも、管理者権限も不要です。Rust ライブラリ、C ABI、HTTP API を通じて、あらゆるエンジンで使えます。

Web サイトとドキュメント: https://kwy404.github.io/valkyr/

> 現状: バージョン 0.1.0 はまだタグ付けされていません。この README の内容はすべて `main` のコードについての説明です。ダウンロードのリンクは、最初のタグができた時点でリリースワークフローが公開するリリースアセットを指しています。それまではソースからビルドしてください ([クイックスタート](#quick-start)を参照)。

## 目次

- [valkyr を選ぶ理由](#why-valkyr)
- [原則](#principles)
- [保護層](#protection-tiers)
- [クイックスタート](#quick-start)
- [Rust ライブラリ](#rust-library)
- [エンジンと連携](#engines-and-integrations)
- [アーキテクチャ](#architecture)
- [検出器](#detectors)
- [機械学習のエイムモデル](#machine-learning-aim-model)
- [評価](#evaluation)
- [カテゴリ別の比較](#comparison-by-category)
- [valkyr だけでは足りない場合](#when-valkyr-is-not-enough)
- [導入の流れ](#adoption-path)
- [BAN、異議申し立て、コミュニティレビュー](#bans-appeals-and-community-review)
- [サーバー API と Webhook](#server-api-and-webhooks)
- [クライアント SDK とプライバシー](#client-sdk-and-privacy)
- [インストーラーとパッケージ](#installers-and-packages)
- [ベンチマーク](#benchmarks)
- [互換性](#compatibility)
- [ワークスペースの構成](#workspace-layout)
- [FAQ](#faq)
- [Web サイト](#website)
- [ライセンス](#license)

<a id="why-valkyr"></a>
## valkyr を選ぶ理由

多くのアンチチートは、クローズドであったり、タイトルごとのライセンスだったり、1 つのプラットフォームに縛られていたり、プレイヤーが中身を確認できないカーネルドライバーのインストールを求めたりします。自前のサーバーを運営する多くのコミュニティは、そもそもそれらを使えません。valkyr は次のような人たちのためのものです。

- 商用アンチチートの予算なしでマルチプレイヤーゲームを出す**インディースタジオ**。
- サーバーは管理できてもクライアントは管理できない運営者による、**プライベートサーバーとコミュニティサーバー** (サバイバル、サンドボックス、シューター)。
- エイムのチェックより、経済、アイテム、テレポートのチェックを必要とする**ロールプレイのコミュニティ**。
- プレイヤーや審判に見せられる証拠を求める**リーグと大会**。
- すでに運用しているクライアント側アンチチートの隣に、監査可能なサーバー側の層を置きたい**大手スタジオ**。

解決すること:

- サーバーがすでに知っている情報に痕跡を残すチートを検出します。スピードハック、飛行、テレポート、ノークリップ、バニーホップスクリプト、連射、露骨なエイムボットと一部の人間らしいエイムボット、トリガーボット、サイレントエイム、壁越しの命中、再送パケット、時計の操作、アイテムの複製、ありえない経済の変化です。
- すべてのフラグを、ルール、測定値、上限とともに説明します。モデレーターは確認でき、プレイヤーは異議を申し立てられます。
- クライアントを決して信用しません。権威はゲームサーバーにあり、クライアント側の信号は重みを加えるだけです。
- サーバーが送る量を減らすためのツールを提供します。可視性カリング、音のカリング、位置のぼかし、ハニーポットのおとりにより、ウォールハックが表示できるものを減らします。

<a id="principles"></a>
## 原則

- **ユーザーモードのみ。** valkyr 自体はカーネルドライバーをインストールせず、管理者権限を必要とせず、ブート時のコンポーネントを持たず、プレイヤーの無関係なファイル、プロセス、個人データをスキャンしません。任意のカーネル層は別のプロジェクトにあり、プレイヤーのオプトインです ([保護層](#protection-tiers)を参照)。
- **プライバシー優先。** 任意のクライアント SDK が送るものは、[PRIVACY.md](PRIVACY.md) にフィールド単位ですべて記載しています。セッションごとのランダムな鍵、ゲーム自身のビルドとファイルのハッシュ、そして少数のはい/いいえで表す改ざんの状態です。ハードウェア識別子、ユーザー名、プロセスの一覧、スクリーンショットは送りません。
- **正直な脅威モデル。** プレイヤーのマシン上にあるものは、その所有者なら回避できます。権威はサーバーにあり、クライアントの信号は疑いをわずかに高めるヒントで、それだけで判断が下ることはありません。[THREAT-MODEL.md](THREAT-MODEL.md) には、valkyr が止められるものと、どんなシステムでも止められないものを記載しています。
- **エンジンに依存しません。** イベントは、メートルと度で表すプレーンな JSON または Rust の構造体です。Unity、Unreal、Godot、Bevy、独自エンジンのどれでも同じ API を使います。
- **説明可能な判定。** すべてのフラグはルール、観測値、上限を示し、すべての判定は各ルールが事後確率にどれだけ寄与したかを列挙します。
- **設定可能なしきい値。** すべての上限とすべてのルールの重みは、`valkyr.toml` または `valkyr_core::Config` のフィールドです。
- **既定では自動の永久 BAN はありません。** ポリシーには、設定しない限り `ban` のしきい値がありません。キック以上のアクションには少なくとも 2 つの独立したルールからの証拠が必要で、証拠は半減期 30 分で減衰し、サーバーによる自動 BAN は、別の設定をしない限り一時的なものです。

<a id="protection-tiers"></a>
## 保護層

| 層 | 動作場所 | 必須か | 内容 |
|---|---|---|---|
| サーバー | ゲームサーバーと valkyr サービス | はい、これが防御の本体です | `valkyr-core` の検出器、信頼台帳、ポリシー。`valkyr-server` の HTTP API、モデレーション、レビュー陪審、Webhook。カリングとおとりのヘルパー。 |
| クライアント | ゲームプロセス内、ユーザーモード | 任意 | `valkyr-client`: 署名付きハートビート、ゲーム自身のファイルの整合性マニフェスト、保護された値、いくつかの改ざん信号。手軽なチートのコストを上げ、重みの低いヒントを加えます。 |
| カーネル | プレイヤーの OS | 任意、プレイヤーのオプトイン | このリポジトリには含まれません。別コンポーネントの [valkyr-guard](#valkyr-guard) (またはすでに配布しているサードパーティのクライアント型アンチチート) を通じてのみ提供します。valkyr がドライバーを必須とすることはありません。 |

サーバー層は単独で動作します。クライアント層やカーネル層が欠けているだけで、誰かが BAN されることはありません。

<a id="valkyr-guard"></a>
**valkyr-guard** は、クライアント側とカーネル側の層を持つ別のプロジェクトです。リアルタイムのユーザーモードスキャナー (`valkyr-scan`)、ローカルエージェント、4 言語の同意画面を持つトレイのコンパニオンアプリ、そして任意のカーネルセンサー (Windows の KMDF ドライバー、Linux の eBPF センサー、macOS の Endpoint Security の設計) で構成されます。カーネルセンサーは既定ではオフです。プレイヤーがコンパニオンアプリから有効にし、ワンクリックで削除でき、保護対象のゲームの実行中だけ動作します。検出結果は Ed25519 で署名されたエンベロープとして `POST /v1/guard/signals` で valkyr-server に届き、`client.guard.*` のヒントになります。クライアントの証拠だけで組み立てた判定は、運営者が信号の種類を strong に指定しない限り `review` にとどまります。valkyr-guard が公開するのはソースと署名なしのビルドだけです。カーネル層を使いたいスタジオは、自分のドライバーに署名して配布します。

<a id="quick-start"></a>
## クイックスタート

1. お使いのプラットフォーム向けのサーバーを [Releases](https://github.com/kwy404/valkyr/releases/latest) から**ダウンロード**します。どのアセットも、バージョンが変わっても同じ名前です。

   | プラットフォーム | セットアップアプリ | パッケージ | アーカイブ |
   |---|---|---|---|
   | Windows x64 | `valkyr-setup-windows-x64.exe` | `valkyr-windows-x64.msi` | `valkyr-x86_64-pc-windows-msvc.zip` |
   | Windows arm64 | `valkyr-setup-windows-arm64.exe` | `valkyr-windows-arm64.msi` | `valkyr-aarch64-pc-windows-msvc.zip` |
   | macOS Apple シリコン | `valkyr-setup-macos-arm64.zip` | `valkyr-macos-arm64.pkg`、`valkyr-macos-arm64.dmg` | `valkyr-aarch64-apple-darwin.tar.gz` |
   | macOS Intel | `valkyr-setup-macos-x64.zip` | `valkyr-macos-x64.pkg`、`valkyr-macos-x64.dmg` | `valkyr-x86_64-apple-darwin.tar.gz` |
   | Linux x64 | `valkyr-setup-linux-x64` | `valkyr-linux-x64.deb`、`.rpm`、`.AppImage` | `valkyr-x86_64-unknown-linux-gnu.tar.gz` |
   | Linux arm64 | `valkyr-setup-linux-arm64` | `valkyr-linux-arm64.deb`、`.rpm`、`.AppImage` | `valkyr-aarch64-unknown-linux-gnu.tar.gz` |
   | Docker | | `ghcr.io/kwy404/valkyr-server` | |

   ```sh
   curl -LO https://github.com/kwy404/valkyr/releases/latest/download/valkyr-x86_64-unknown-linux-gnu.tar.gz
   tar xzf valkyr-x86_64-unknown-linux-gnu.tar.gz && cd valkyr-*-x86_64-unknown-linux-gnu
   ```

   または、Rust 1.87 以降でソースからビルドします: `cargo build --release -p valkyr-server --bins` (バイナリ `valkyr` と `valkyr-server` が `target/release` にできます)。

2. **設定を作成してサーバーを起動します。**

   ```sh
   valkyr init     # writes valkyr.toml with five fresh random keys (ingest, read, review, moderator, admin)
   valkyr run      # listens on 127.0.0.1:7420
   ```

3. **イベントを送ります。** ゲームサーバーは、`valkyr.toml` の `ingest` キー (`game-server` エントリのキー) を使ってテレメトリーを POST します。このバッチでは、プレイヤー 7 が 50 ms ごとに 1 メートル移動します。上限 7 m/s に対して 20 m/s です。

   ```sh
   INGEST_KEY=vk_...   # from valkyr.toml
   python3 -c 'import json; print(json.dumps({"events": [{"type": "frame", "player": 7, "seq": i + 1, "client_time_ms": i * 50, "server_time_ms": i * 50 + 30, "position": {"x": i, "y": 0, "z": 0}, "yaw": 0, "pitch": 0, "on_ground": True, "jump": False} for i in range(200)]}))' > batch.json
   curl -s -X POST http://127.0.0.1:7420/v1/matches/m1/events \
     -H "Authorization: Bearer $INGEST_KEY" -H "Content-Type: application/json" \
     --data-binary @batch.json
   ```

4. **判定を確認します。** レスポンスには、バッチのすべての判定が含まれます。それぞれが理由を説明しています (一部省略)。

   ```json
   {"accepted":200,"verdicts":[{"player":7,"flags":[{"rule":"movement.speed","category":"movement",
     "summary":"averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance",
     "evidence":[{"name":"speed","observed":20.0,"limit":7.7,"unit":"m/s"}]}],
     "probability":0.712,"action":"review","reason":"review: probability 0.712 from 1 rule(s) (movement.speed)"}]}
   ```

   1 つのルールだけでは、最大でも `review` にしか達しません。キック以上のアクションには、2 つ目の独立したルールが必要です。後からプレイヤーの状態を読むには `read` キーを使います: `curl -H "Authorization: Bearer $READ_KEY" http://127.0.0.1:7420/v1/players/7/trust`。

5. **Webhook を追加します。** `valkyr.toml` で、`valkyr init` が書き出した `[[webhooks]]` ブロック (ランダムなシークレットがすでに入っています) のコメントを外し、`url` を受信先に向けて再起動します。すべての配信は署名されています。検証のコードは[サーバー API と Webhook](#server-api-and-webhooks) をご覧ください。

同じ手順は Web サイトの[クイックスタート](https://kwy404.github.io/valkyr/docs/quick-start.html)にもあります。Docker の場合: マウントするファイルに `bind = "0.0.0.0:7420"` と `state_dir = "/var/lib/valkyr"` を書いて、`docker run -p 7420:7420 -v ./valkyr.toml:/etc/valkyr/valkyr.toml ghcr.io/kwy404/valkyr-server` を実行します。

<a id="rust-library"></a>
## Rust ライブラリ

Rust のゲームサーバーは、間にサービスを挟まずにエンジンを直接組み込めます。

```sh
cargo add valkyr-core
```

```rust
use valkyr_core::{Action, Config, Engine, Event, Frame, Vec3};

fn main() {
    // Defaults are tuned for a shooter; every threshold is a public field.
    let mut config = Config::default();
    config.movement.max_speed = 7.0; // meters per second
    config.trust.policy.kick = Some(0.97); // posterior probability
    let mut engine = Engine::new(config);

    // Player 7 covers 1 m every 50 ms: 20 m/s against a 7 m/s limit.
    for i in 0..200u64 {
        let frame = Frame {
            player: 7,
            seq: i + 1,
            client_time_ms: i * 50,
            server_time_ms: i * 50 + 30,
            position: Vec3::new(i as f64, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            jump: false,
        };
        for verdict in engine.ingest(&Event::Frame(frame)) {
            for flag in &verdict.flags {
                println!("{}: {}", flag.rule, flag.summary);
            }
            println!("  -> {:?} ({})", verdict.action, verdict.reason);
        }
    }

    let report = engine.trust(7, 10_000);
    println!("trust {:.1} / 100, action {:?}", report.trust, report.action);
    // One rule alone never enforces: kick and above need two distinct rules.
    assert!(matches!(report.action, Action::Log | Action::Review | Action::ShadowQueue));

    // Everything a reviewer needs, as JSON.
    let bundle = engine.evidence(7, 10_000, None);
    println!("{} flags in the evidence bundle", bundle.flags.len());
}
```

出力 (1 つのルールの証拠は重みの 3 倍で飽和するので、確率は 0.713 で止まります):

```text
movement.speed: averaged 20.00 m/s over 500 ms, limit 7.70 m/s with tolerance
  -> None (no action: probability 0.092 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Log (log: probability 0.333 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Review (review: probability 0.712 from 1 rule(s) (movement.speed))
...
trust 28.8 / 100, action Review
5 flags in the evidence bundle
```

その他のエントリポイント: `Engine::set_world` (視線判定用のレベルのコライダーと遮蔽物)、`Engine::detect` (台帳を通さない生のフラグ)、`Engine::judge`、`Engine::match_reports`、`Engine::start_recording` と `Recording::replay` (エンジンは時計も乱数源も読まないので、記録は同じ判定に再生されます)、`valkyr_core::visibility` (カリング、可聴性、位置のぼかし、おとりの配置)、`valkyr_core::review::ReviewBoard` (陪審)。[Rust SDK ガイド](https://kwy404.github.io/valkyr/docs/sdk-rust.html)とクレートのドキュメントをご覧ください。

<a id="engines-and-integrations"></a>
## エンジンと連携

| エンジンまたは言語 | 方法 | 状態 | ガイド |
|---|---|---|---|
| Rust (Bevy、独自エンジン) | プロセス内で `valkyr-core` | テスト済み | [sdk-rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) |
| C、C ABI を持つあらゆるエンジン | `valkyr-ffi` (`cdylib` と `staticlib`) と [`valkyr.h`](crates/valkyr-ffi/include/valkyr.h) | `cargo test -p valkyr-ffi` が MSVC でコンパイルして実行 | [bindings/c](bindings/c/README.md)、[sdk-c](https://kwy404.github.io/valkyr/docs/sdk-c.html) |
| C++ と Unreal Engine | ヘッダーオンリーの C++17 RAII ラッパー `valkyr.hpp`、例外なし | MSVC でコンパイルして実行。Unreal の注意点は Unreal のプロジェクト内ではビルドしていない | [bindings/cpp](bindings/cpp/README.md)、[sdk-cpp](https://kwy404.github.io/valkyr/docs/sdk-cpp.html) |
| C#、Unity と .NET | 単一ファイルの P/Invoke ラッパー `Valkyr.cs` | .NET Framework 4.8.1 でコンパイルしてスモークテスト済み。Unity の例は未テスト | [bindings/csharp](bindings/csharp/README.md)、[sdk-csharp](https://kwy404.github.io/valkyr/docs/sdk-csharp.html) |
| Godot 4 | 専用サーバー上で HTTP を使って valkyr-server と通信する GDScript ブリッジ | 未テストのサンプル | [bindings/godot](bindings/godot/README.md)、[sdk-godot](https://kwy404.github.io/valkyr/docs/sdk-godot.html) |
| HTTP を扱えるもの全般 | valkyr-server の JSON API | プロトコルの説明と curl の例 | [integrations/http-bridge](integrations/http-bridge/README.md) |

ゲームサーバーを自分で書いている場合は、[自作のゲーム](https://kwy404.github.io/valkyr/docs/your-own-game.html)から始めてください。

### ゲームとの連携

既存のゲーム向けのサーバー側ブリッジは [`integrations/`](integrations/README.md) にあります。どれも運営者自身のゲームサーバー上でのみ動作し、プレイヤーのマシンで動くもの、ゲームクライアントのメモリを読むもの、ゲーム自身のアンチチートに干渉するものはありません。

| | ゲーム | ブリッジ | 状態 | ガイド |
|---|---|---|---|---|
| シューター | Counter-Strike 2 | CounterStrikeSharp プラグイン (C#、.NET 8) | 未テストのサンプル、単位変換はコンパイルしてテスト済み | [ガイド](https://kwy404.github.io/valkyr/docs/games/cs2-counterstrikesharp.html)、[ソース](integrations/cs2-counterstrikesharp/README.md) |
| サンドボックス | Minecraft (Paper) | Paper プラグイン (Java 21) | 未テストのサンプル | [ガイド](https://kwy404.github.io/valkyr/docs/games/minecraft-paper.html)、[ソース](integrations/minecraft-paper/README.md) |
| サバイバル | Rust (Oxide/uMod) | Oxide プラグイン (C#) | 未テストのサンプル | [ガイド](https://kwy404.github.io/valkyr/docs/games/rust-oxide.html)、[ソース](integrations/rust-oxide/README.md) |
| サンドボックス | Garry's Mod | サーバー側の Lua アドオン | 未テストのサンプル | [ガイド](https://kwy404.github.io/valkyr/docs/games/garrysmod.html)、[ソース](integrations/garrysmod/README.md) |
| ロールプレイ | GTA V (FiveM) | サーバーリソース (Lua) | 未テストのサンプル | [ガイド](https://kwy404.github.io/valkyr/docs/games/fivem.html)、[ソース](integrations/fivem/README.md) |
| MOBA | Dota 2 カスタムゲーム | カスタムゲームの VScript (Lua)、カスタムゲームのみ | 未テストのサンプル | [ガイド](https://kwy404.github.io/valkyr/docs/games/dota2-custom-games.html)、[ソース](integrations/dota2-custom-games/README.md) |
| すべて | HTTP を使えるあらゆるゲーム | シンプルな HTTP と JSON | プロトコルの説明 | [ガイド](https://kwy404.github.io/valkyr/docs/games/http-bridge.html)、[ソース](integrations/http-bridge/README.md) |

「未テストのサンプル」とは、コードはプラットフォームの公開 API に従っているものの、まだ実際のゲームサーバーで動かしていないという意味です。各 README に確認すべき点を記載しています。

より大きなカタログは、別プロジェクトの [valkyr-integrations](https://github.com/kwy404/valkyr-integrations) にあります。ゲームエンジン (Unity、Godot、Unreal、Bevy、Roblox)、SDK (Node.js、Python、Go、Java、.NET)、Source と GoldSrc のサーバー、Minecraft Java 版と Bedrock 版のサーバーとプロキシ、サバイバルゲーム、ロールプレイのフレームワーク、リーグのマッチ Webhook にわたる 48 件のエントリがあり、それぞれに 4 言語のインストール手順と状態ラベル (テスト合格、コンパイル確認済み、実サーバーでは未テスト、ドキュメントのみ) が付いています。

<a id="architecture"></a>
## アーキテクチャ

```text
 game server (authority)              valkyr (library in process, or valkyr-server over HTTP)
+---------------------------+  events  +-----------------------------------------------------------+
| simulation, hit checks    |--------->| detectors: movement, view, combat, aim, info, network,    |
| + bridge, SDK or library  |          | economy, state, aim.model, aim.seq, stats, accounts       |
+---------------------------+          |      | flags (rule, measured values, limits)              |
     ^          |                      |      v                                                    |
     |          | culled state:        | trust ledger: Bayesian log odds, decay, groups, caps      |
     |          | only what each       |      | verdicts (probability, action, explanation)        |
     |          | client may see/hear  |      v                                                    |
     |          v                      | policy: log, review, shadow_queue, kick, restrict         |
     |    game clients                 +------+----------------------------------------------------+
     |    + valkyr-client (optional):         |
     |      signed heartbeats, relayed by     +--> action queue (GET /v1/actions), signed webhooks,
     |      the game server as client hints   |    bans and appeals, review jury, audit log,
     |    + valkyr-guard (separate, opt in):  |    SSE stream, Prometheus metrics
     |      signed guard signals as hints     |
     +----------------------------------------+  actions back to the game server
```

<a id="detectors"></a>
## 検出器

すべてのフラグはルール ID を持ちます。以下の既定値は `valkyr_core::Config::default()` によるもので、重みは `trust.rule_llr` にある既定の対数尤度比です。どれもゲームごとに変更できます。

| ルール | 測定するもの | 主な既定値 | 重み |
|---|---|---|---:|
| `movement.speed` | ウィンドウ内の平均水平速度 (レイテンシーの許容あり) | `max_speed` 7.0 m/s、`speed_tolerance` 0.1、ウィンドウ 500 から 1000 ms | 1.6 |
| `movement.teleport` | サーバーが許可したスポーンによらない位置の跳躍 | `teleport_distance` 10 m | 2.0 |
| `movement.fly` | 重力が許すより長い滞空 | `gravity` 20 m/s2、`hover_limit_ms` 450 | 2.2 |
| `movement.jump` | 可能な高さを超えるジャンプ | `max_jump_height` 1.3 m、`height_tolerance` 0.25 | 1.5 |
| `movement.noclip` | 宣言されたコライダーを通り抜ける経路 | `collider_skin` 0.05 m | 2.2 |
| `movement.ground_spoof` | 何もない場所に立っているという主張 | `ground_spoof_frames` 20 | 0.8 |
| `movement.bhop` | 完璧なタイミングの連続ジャンプ | `bhop_min_hops` 8、`bhop_perfect_ratio` 0.9 | 1.6 |
| `movement.invalid` | 有限でない値や不正な形式の値 | | 2.0 |
| `view.pitch`、`view.spin` | 範囲外のピッチ、スピンボットの回転 | `max_pitch` 90 度、600 ms で `spin_degrees` 1800 | 3.0、2.5 |
| `combat.fire_rate`、`combat.cooldown` | 武器テーブルより速い射撃やアビリティ | 武器 0: 100 ms、許容 8 ms、違反 3 回。クールダウンの許容 50 ms | 2.2、2.0 |
| `combat.hit_invalid`、`combat.range`、`combat.through_wall` | 巻き戻したヒットボックスの外、射程外、壁越しの命中の主張 | 最大 400 ms の巻き戻し、射程 150 m、無効な命中 3 回 | 1.2、1.5、1.2 |
| `combat.silent_aim` | プレイヤーが見ていた方向から遠い標的への命中 | `silent_aim_deg` 8 | 1.8 |
| `aim.snap` | 射撃の直前の大きな視点のスナップ | 40 ms 以内に 12 度以上、60 秒以内に 3 回 | 2.0 |
| `aim.trigger` | クロスヘアが標的に届いた瞬間の射撃 | 8 サンプル以上で遅延の中央値が 45 ms 未満 | 2.5 |
| `aim.reaction` | 人間離れした反応時間 | 8 サンプル以上で中央値が 120 ms 未満 | 2.0 |
| `aim.model` | マッチごとの 14 個のエイム特徴に対するロジスティックモデル | 標的の捕捉 12 回の後で確率 0.97 | 2.5 |
| `aim.seq` | ティックごとの視点の動きに対するシーケンスモデル (下記参照) | 10 ウィンドウの後で集計 1.77 対数オッズ | 2.0 |
| `stats.outlier`、`aim.outlier` | プレイヤーの腕前の帯から大きく外れている | z スコア 3.0、レーティング 250 ごとの帯、40 サンプル | 1.2 |
| `info.wallhack` | 見えない敵の追跡と先置きエイム | 隠れたフレーム 600 以上、出現 6 回以上でスコア 0.75 | 2.6 |
| `info.decoy` | そのプレイヤーにだけ送ったハニーポットのおとりを見る | 2.5 度以内を 8 フレーム、2 エピソード | 3.5 |
| `network.replay`、`network.clock_regress` | 繰り返されたシーケンス番号、逆行する時計 | リプレイウィンドウ 64 | 1.6、0.6 |
| `network.timescale` | 速く進むクライアントの時計 (スピードハック) | 8 秒間でドリフトの許容 4% | 2.5 |
| `network.rate` | ティックレートが許すより多いパケット | 90 Hz | 1.0 |
| `network.fake_lag` | 保留したパケットをまとめて放出して有利を得る | バースト 4 回、比率 0.65 | 2.0 |
| `network.macro` | 機械的に規則正しい射撃のタイミング | 16 回の射撃でエントロピーが 1.2 ビット未満 | 1.5 |
| `economy.negative`、`.ceiling`、`.gain`、`.rate`、`.desync`、`.dupe` | ゲームが宣言する所持金とアイテムの不変条件 | リソースごとのルール。残高のチェーンのチェック | 1.5 から 2.5 |
| `state.mismatch`、`state.bounds` | サーバー側の事実 (弾薬、体力、クールダウン) に対するクライアントの主張 | 10 秒以内に不一致 3 回、許容 0.5 または 2% | 1.4、2.0 |
| `account.smurf`、`account.alt`、`account.linked`、`account.evasion` | オプトインのアカウントチェック | 既定ではオフ | 0.3 から 0.7 |
| `client.problem`、`client.signal`、`client.guard.*` | クライアント層のヒント (ハートビートの問題、改ざん信号、Guard の信号) | 単独では `review` 止まり | 0.3 から 1.0 |

相関のある学習済みのエイム信号 (`aim.model`、`aim.seq`、`stats.outlier`、`aim.outlier`、`aim.reaction`) は 1 つの証拠グループになります。最も強い信号に、他の信号の半分を加え、上限は 4.5 対数オッズで、1 つの情報源として数えます。事前確率は 0.02 で、ポリシーは確率 0.10 (log)、0.60 (review)、0.85 (shadow queue)、0.97 (kick)、0.995 (restrict、1440 分) で動作し、`ban` はオフです。要約付きの完全な一覧は[検出器](https://kwy404.github.io/valkyr/docs/detectors.html)、すべてのオプションは[設定](https://kwy404.github.io/valkyr/docs/configuration.html)と [`docs/config.example.toml`](docs/config.example.toml) をご覧ください。

<a id="machine-learning-aim-model"></a>
## 機械学習のエイムモデル

`aim.seq` は、`valkyr-core` に同梱された小さな 1 次元の時間畳み込みネットワークです ([`crates/valkyr-core/models/aim-seq.json`](crates/valkyr-core/models/aim-seq.json))。外部のランタイムなしでエンジンの中で動作します。

```text
match ticks (32 Hz) -> windows of 64 ticks before and 16 after each shot or target acquisition
  -> 15 channels per tick (yaw and pitch rate, speed, acceleration, off grid ratio, aim error and its rate,
     visibility, on target, time since appearance, shot, hit)
  -> conv1d 15->16 k5, conv1d 16->16 k5 d2, conv1d 16->16 k3 d2, global mean and max, dense 32->16->1 (3841 weights)
  -> Platt calibration (class balanced) so window log odds read as likelihood ratios
  -> match aggregate: mean of the calibrated window log odds, fires at 1.77 after at least 10 windows
  -> aim.seq flag, combined with rules and statistics in the aim_learned group -> trust ledger
  -> human review outcomes -> labels for the next training run (valkyr_core::learning::LabelStore)
```

各フラグは、スコアを最も押し上げたウィンドウと入力チャンネルを示します (オクルージョンによる寄与の分析)。レビュー担当者は、どの交戦がおかしく見えたのかを確認できます。

学習と検証に使ったものとは別のシードでの、トレーナーによるホールドアウトの結果です ([`docs/data/ml-eval.json`](docs/data/ml-eval.json))。

| 指標 | 値 |
|---|---:|
| ウィンドウの AUC、エイムチート対正規プレイヤー | 0.959 |
| プレイヤーのマッチの AUC、エイムチート対正規プレイヤー | 0.8582 |
| しきい値を超えた正規プレイヤーのマッチ | 1408 件中 0 件 (1000 件あたり 0、95% 上限 1.92) |
| しきい値での検出: 露骨なエイムボット | 100% |
| しきい値での検出: トリガーボット | 77.8% |
| しきい値での検出: 人間らしいエイムボット | 45.8% |
| しきい値での検出: 低 FOV のアシスト | 25.0% |
| キャリブレーション (ウィンドウ): Brier スコア、対数損失 | 0.0728、0.2384 |
| 推論、シングルスレッド、リリースビルド | ウィンドウあたり約 37.6 us |

再現方法 (決定論的で、同じシードならスレッド数に関係なくバイト単位で同一のモデルになります。16 スレッドのデスクトップで、ビルド後に約 35 秒の処理です):

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

学習の詳細、オプション、レビュー担当者のラベルの入力については、[tools/valkyr-train/README.md](tools/valkyr-train/README.md) と [ML モデル](https://kwy404.github.io/valkyr/docs/ml-model.html)をご覧ください。以前からあるロジスティックモデル `aim.model` (14 個の標準化した特徴) は、シミュレーターでテストの AUC 0.874 に達します。

見えるもの: 時間に沿ったエイムの形 (スムージング、行き過ぎ、クロスヘアの誤差に対するタイミング)。見えないもの: 情報系のチート (ウォールハック、レーダー、ESP)、プレイヤーのエイムの仕方を一切変えないもの、そして正規の分布の中に収まるほど微妙なエイムアシスト。

<a id="evaluation"></a>
## 評価

すべての数値は、ベースシード 20261204 での `cargo run -p valkyr-sim --release -- eval` によるものです ([`examples/sim/RESULTS.md`](examples/sim/RESULTS.md)、[`docs/data/eval.json`](docs/data/eval.json))。40 回のウォームアップマッチの後に、混在マッチ 300 件 (それぞれ正規プレイヤー 7 人とチーター 3 人) と、正規プレイヤーだけのマッチ 100 件を、120 秒、32 Hz、10 人で実行しています。検出とは、マッチ中に信頼台帳が `review` 以上のアクションに達したことを意味します。検出までの時間 (TTD) は、チートを有効にした瞬間から測っています。

| チート | プレイヤーのマッチ数 | 検出 (review 以上) | 何らかのフラグ | TTD の中央値 |
|---|---:|---:|---:|---:|
| 露骨なエイムボット | 57 | 100.0% | 100.0% | 19.4 s |
| 人間らしいエイムボット | 57 | 21.1% | 45.6% | 68.4 s |
| 低 FOV のアシスト | 57 | 1.8% | 21.1% | 70.9 s |
| トリガーボット | 57 | 66.7% | 89.5% | 51.5 s |
| ウォールハック | 56 | 0.0% | 5.4% | - |
| クローゼットウォールハック | 56 | 0.0% | 3.6% | - |
| レーダー | 56 | 0.0% | 0.0% | - |
| ESP (おとりあり) | 56 | 3.6% | 28.6% | 58.4 s |
| スピードハック | 56 | 100.0% | 100.0% | 17.0 s |
| 飛行 | 56 | 100.0% | 100.0% | 22.4 s |
| テレポート | 56 | 100.0% | 100.0% | 35.1 s |
| バニーホップスクリプト | 56 | 96.4% | 100.0% | 40.4 s |
| フェイクラグ | 56 | 5.4% | 58.9% | 72.9 s |
| 再送フレーム | 56 | 100.0% | 100.0% | 20.1 s |
| 連射速度 | 56 | 85.7% | 100.0% | 33.9 s |
| アイテム複製 | 56 | 100.0% | 100.0% | 25.3 s |

正規プレイヤーでの誤検知 (混在マッチと正規プレイヤーだけのマッチの合計):

| 正規プレイヤーのタイプ | プレイヤーのマッチ数 | 1000 件あたりの review 以上 | 1000 件あたりの何らかのフラグ |
|---|---:|---:|---:|
| カジュアル | 517 | 0.0 | 21.3 |
| 平均 | 517 | 0.0 | 40.6 |
| 上級 | 517 | 0.0 | 30.9 |
| プロ | 517 | 1.9 | 50.3 |
| 回線不良 | 516 | 0.0 | 52.3 |
| ホイールでバニーホップ | 516 | 0.0 | 42.6 |
| **全体** | **3100** | **0.3** (3100 件中 1 件) | **39.7** |

検出器の系統ごとの ROC (陽性: その系統のチーター、陰性: 正規プレイヤーのマッチ 3100 件すべて):

- エイム、シーケンスモデルの集計値 (チェックポイントの最大値): AUC 0.998
- エイム、ロジスティックのエイムモデルの確率: AUC 0.885
- エイム、`aim.*` ルールによる証拠: AUC 0.800
- ネットワーク、`network.*` ルールによる証拠: AUC 0.908
- 移動、`movement.*` ルールによる証拠: AUC 0.875
- 情報、`info.*` ルールによる証拠: AUC 0.527 (隠れた敵の追跡比率 0.514、先置きエイム比率 0.503)

スマーフのチェック (オプトイン): 12 件のスマーフの系列すべてに、中央値で 5 マッチ目までにフラグを立て、正規の新規アカウントの系列 36 件には 1 件もフラグを立てませんでした。

**今も難しいこと:**

- **人間らしいエイムボットと低 FOV のアシスト。** そのエイムは、人間と同じ運動のパイプライン (スムージング、行き過ぎ、量子化されたマウス) を通ります。`aim.seq` によって人間らしいエイムボットはおよそ 5 マッチに 1 回 review に達するようになりましたが、低 FOV のアシストは 1 マッチの中で review に達することはほとんどありません。
- **ウォールハック、クローゼットウォールハック、レーダー。** このシミュレーションでは、情報系の特徴の AUC は 0.5 付近です。正規のプレイヤーも、敵がいそうな角度や音が聞こえた敵を狙うからです。ここではこれらのチートは検出されません。本当の防御は、隠れた敵をクライアントに送らないカリングです。
- **ESP。** おとりは、チーターがそれを見たときにだけ証拠になります。ESP のプレイヤーのおよそ 5 人に 1 人がマッチごとにフラグを立てられ、20 人に 1 人が review に達します。
- **100 ms 付近のトリガーボット**は、最も速い正規プレイヤーと重なります。`aim.seq` を使うと、3 マッチに 2 回が review に達します。
- **フェイクラグ**は回線不良に似ています。マッチのおよそ 59% でフラグが立ちますが、review に達することはまれです。
- **正規プレイヤーのノイズ。** 正規プレイヤーのマッチのおよそ 100 件に 4 件で何らかのフラグが立ちます (主におとりとの偶然の一致と、腕前の帯からの外れ値)。プロのプレイヤーのマッチ 3100 件中 1 件が review に達しました。
- **シミュレーションは実環境ではありません。** シミュレーターは検出器と一緒に書かれました。これらは実環境の精度ではなく、回帰テストの数値と、証拠モデルの健全性チェックとして扱ってください。対応を取る前に、ご自身のサーバーで valkyr を記録のみのモードで動かしてください。

<a id="comparison-by-category"></a>
## カテゴリ別の比較

製品ではなくカテゴリで比較しています。「典型的」とはカテゴリによくある形を指し、個々の製品によって異なります。

| 基準 | カーネル型クライアントアンチチート | サーバー側の ML システム | リーグのクライアントアンチチート | プラグイン型のサーバーアンチチート | valkyr |
|---|---|---|---|---|---|
| 費用 | 典型的にはタイトルごとのライセンス、またはプラットフォームに同梱 | 典型的には商用サービス | 典型的にはプレイヤーは無料で、リーグが負担 | 無料または低価格が多い | 無料、MIT OR Apache-2.0 |
| オープンソース、監査可能性 | いいえ | いいえ | いいえ | 場合による | はい。コード、モデル、学習、評価 |
| 収集するデータ | ゲームの実行中、マシンを広く見る | ゲームプレイのテレメトリー | マッチ中、マシンを広く見る | 1 つのゲームのゲームプレイイベント | ゲームプレイイベント。任意のクライアント SDK は [PRIVACY.md](PRIVACY.md) のフィールドだけを送る |
| カーネルドライバー、プレイヤーの信頼 | 必須、ブート時に読み込まれることもある | なし | 必須の場合もある | なし | なし。カーネル層は別のオプトインの valkyr-guard を通じてのみ |
| プラットフォーム | 通常は Windows が優先 | サーバー側、クライアントは問わない | 通常は Windows | 1 つのゲームまたはサーバーソフトウェア | Windows、macOS、Linux のサーバー。クライアントは問わない |
| 導入にかかる時間 | ベンダーとの統合 | ベンダーとの統合 | プレイヤーがクライアントをインストール | プラグインをインストール | サーバー側なら半日。ブリッジと SDK あり |
| 誤検知の透明性 | ほとんど公開されない | ほとんど公開されない | ほとんど公開されない | 製品による | ROC と正規マッチ 1000 件あたりの誤検知を公開し、再現可能 |
| ML エイムモデル | 製品による | あり、クローズド | まれ | まれ | あり、オープン、再学習可能 |
| サーバー権威の機能 (カリング、ハニーポット) | 対象外 | 場合による | 対象外 | 場合による | カリング、音のカリング、ぼかし、おとり |
| コミュニティレビュー | なし | なし | 管理者による場合がある | なし | 陪審員の正確さと共謀のチェックを備えた組み込みの陪審 |
| Webhook と API | ベンダー固有 | ベンダー固有 | 限定的 | 製品による | 文書化された HTTP API、署名付き Webhook、SSE ストリーム |
| セルフホスト | いいえ | 通常はいいえ | いいえ | はい | はい。単一バイナリまたはコンテナ |
| 対応ゲーム | 組み込んだタイトル | 組み込んだタイトル | リーグが対応するゲーム | 1 つのゲーム | サーバーがイベントを送れるあらゆるゲーム |

<a id="when-valkyr-is-not-enough"></a>
## valkyr だけでは足りない場合

> **valkyr だけに頼る前に、これを読んでください。**
>
> - **DMA ハードウェア**は、PCIe カードからゲームのメモリを読みます。マシン上の何からも見えません。
> - **ハイパーバイザー型のチート**は OS よりも下で動きます。
> - **外部のエイムハードウェア** (マウスを模倣する入力デバイス、コンピュータービジョンを使う映像キャプチャ) は、マシンから見て人間らしい入力を生み出します。
> - **サーバー権威のないゲームでのクライアントの改ざん。** クライアントが命中、位置、インベントリを決め、サーバーがそれをそのまま信じるなら、どんなサーバー側のアンチチートも真実と嘘を見分けられません。
> - **規律を持って使われる情報系のチート** (正規のエイムでプレイしながら、2 台目の画面に表示するレーダー) は、テレメトリーにほとんど何も残しません。
>
> valkyr が検出できるのは、プレイヤーのプレイの仕方を変えるものだけです。クライアント側のハードルを上げるには、クライアント型アンチチートと組み合わせてください。valkyr はサーバー側の権威と証拠の層として残し、クライアント型アンチチートの検出結果を `client.*` のヒント (または `POST /v1/guard/signals`) として転送し、信頼台帳でまとめて重み付けします。まずはサーバーを権威にし、クライアントが知るべきでないものをカリングしてください。そうすれば、チートの種類を丸ごと、検出するのではなく取り除けます。

<a id="adoption-path"></a>
## 導入の流れ

1. **サーバー側を半日で。** valkyr-server を起動し、ゲームサーバーかブリッジからフレームと射撃を送り、すべてのアクションを `log` にしたまま、数日間判定を見守ります。
2. **対応を始める。** キックと一時 BAN、モデレーション用チャンネルへの Webhook、レビュー陪審、異議申し立てを有効にします。ゲームが許すところでは、カリングとおとりを追加します。
3. **クライアント層。** ゲームに `valkyr-client` のハートビートを組み込みます。改ざんがヒントとしてサーバーに見えるようになります。
4. **任意のカーネル層。** 競技用のキューに限って、別プロジェクトの valkyr-guard のカーネルセンサーをプレイヤーのオプトインとして提供するか、すでに運用しているクライアント型アンチチートを使い続け、その検出結果をヒントとして取り込みます。

<a id="bans-appeals-and-community-review"></a>
## BAN、異議申し立て、コミュニティレビュー

- **アクション:** `log`、`review`、`shadow_queue`、`kick`、`restrict` (一時的)、`ban` (設定しない限りオフ)。モデレーターは警告とキックも使えます (`POST /v1/warnings`、`POST /v1/kicks`)。
- **BAN:** 種類は `shadow` (プレイヤーはプレイを続けられますが、他の疑わしいプレイヤーとマッチングされます)、`temporary`、`permanent` で、スコープは `global`、`game:<id>`、`server:<id>`、`league:<id>` です。すべての BAN は証拠バンドルを保存します。最近のフラグ、Guard の信号、リプレイ ID、モデルのスコア、信頼度レポートです。
- **自動 BAN:** 信頼度のポリシーによる自動 BAN は既定で `temporary` で、`[bans] auto = "permanent"` を設定しない限り `permanent` になることはありません。
- **BAN ウェーブ:** `wave_mode = "interval"` または `"delay"` にすると、BAN はキューに入り、(揺らぎを加えて) まとめて有効になるので、チート作者はどのビルドが検出されたのか判別できません。
- **異議申し立て:** `POST /v1/bans/{id}/appeals` の後、モデレーターが維持、取り消し (BAN を解除し信頼度をクリア)、または軽減を決めます。`appeal_jury = true` の場合、すべての異議申し立てでレビューの案件が開かれます。
- **コミュニティレビュー陪審:** 案件ごとに陪審員 7 人、最低 5 票、0.7 の特別多数、信頼度と過去の正確さによる陪審員の重み付け、非公開の投票、共謀の検出 (`GET /v1/review/collusion`)、そして `/review` のレビューページ。結果は学習ラベルにできます。
- **BAN 回避** (オプトイン): アカウントとデバイスのリンクはソルト付きハッシュとしてのみ保存し、`GET /v1/players/{id}/standing` で参加時のチェックを行います。

詳しくは [BAN と異議申し立て](https://kwy404.github.io/valkyr/docs/bans-appeals.html)と[コミュニティレビュー](https://kwy404.github.io/valkyr/docs/community-review.html)をご覧ください。

<a id="server-api-and-webhooks"></a>
## サーバー API と Webhook

Bearer キーには `ingest`、`read`、`review`、`moderator`、`admin` のロールがあります (admin はすべてを行えます)。キーごとのレート制限 (`Retry-After` 付きの 429) があり、すべての POST で `Idempotency-Key` を使えます。完全な仕様は [`docs/openapi.json`](docs/openapi.json) (OpenAPI 3.1) で、Webhook のボディは [`docs/schemas`](docs/schemas) に記述され、[API リファレンス](https://kwy404.github.io/valkyr/docs/api.html)はそこから生成しています。

| メソッド | パス | ロール | 用途 |
|---|---|---|---|
| POST | `/v1/matches/{match_id}/events` | ingest | テレメトリーを送信し、判定を受け取る |
| PUT | `/v1/matches/{match_id}/world` | ingest | レベルのジオメトリを宣言する |
| POST | `/v1/matches/{match_id}/end` | ingest | マッチを終了する |
| GET | `/v1/actions` | ingest | カーソルを使って処分のキューをポーリングする |
| GET | `/v1/players/{player}/trust` | read | 信頼度レポート |
| GET | `/v1/players/{player}/verdicts` | read | 判定の履歴、新しい順 |
| GET | `/v1/players/{player}/evidence` | read | 証拠バンドル |
| POST | `/v1/players/{player}/clear` | admin | 異議申し立てを認める: 信頼度と判定の履歴をクリア |
| POST | `/v1/sessions` | ingest | クライアントのハートビートセッションを開く |
| POST | `/v1/sessions/{session_id}/heartbeat` | ingest | ハートビートを検証する |
| POST | `/v1/review/jurors` | admin | 陪審員を追加または更新する |
| POST, GET | `/v1/review/cases` | admin, review | 案件を開く、陪審員の案件を一覧する |
| GET | `/v1/review/cases/{case_id}` | review | 案件と証拠 |
| POST | `/v1/review/cases/{case_id}/votes` | review | 投票する |
| POST | `/v1/review/cases/{case_id}/close` | admin | 案件を閉じる |
| GET | `/v1/review/collusion` | admin | 多数派に反して一緒に投票する陪審員のペア |
| POST, GET | `/v1/bans` | moderator | プレイヤーを BAN する、BAN を一覧する |
| GET, DELETE | `/v1/bans/{ban_id}` | moderator | 証拠付きの BAN、BAN の解除 |
| POST | `/v1/bans/{ban_id}/appeals` | moderator または ingest | 異議を申し立てる |
| GET | `/v1/appeals` | moderator | 異議申し立てを一覧する |
| POST | `/v1/appeals/{appeal_id}/decision` | moderator | 維持、取り消し、または軽減 |
| POST | `/v1/warnings`、`/v1/kicks` | moderator | プレイヤーに警告する、キックする |
| GET | `/v1/waves` | moderator | BAN ウェーブの状態 |
| POST | `/v1/waves/run` | admin | BAN ウェーブを今すぐ実行する |
| POST | `/v1/links` | moderator または ingest | アカウントのリンクトークンを記録する (オプトイン) |
| GET | `/v1/players/{player}/links` | moderator | リンクされたアカウント |
| GET | `/v1/players/{player}/standing` | ingest または read | 参加時のチェック: 有効な BAN と回避のリスク |
| POST | `/v1/guard/signals` | ingest | 署名付きの Guard の信号 (ヒント) |
| GET | `/v1/stream` | read | Server-Sent Events のライブストリーム |
| GET | `/v1/audit` | admin | 監査ログの末尾 |
| GET | `/v1/health` | なし | ヘルスチェック |
| GET | `/metrics` | なし、またはメトリクス用トークン | Prometheus のメトリクス |
| GET | `/review` | なし (ページ。API の呼び出しには review キーが必要) | レビュー陪審の Web ページ |

**Webhook。** イベントの種類: `verdict`、`action`、`review.closed`、`kick`、`warning`、`ban.created`、`ban.activated`、`ban.updated`、`ban.revoked`、`ban.expired`、`wave.executed`、`appeal.filed`、`appeal.decided`、`guard.signal`。形式は `json` または `discord` です。各リクエストには `Valkyr-Event`、`Valkyr-Delivery`、そして次のヘッダーが付きます。

```text
Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
```

失敗した配信 (ネットワークエラー、5xx、429) は指数バックオフで再試行されます。ネイティブに配信できるのは `http://` の受信先だけです (サービスに TLS クライアントはありません)。`https://` の受信先の前には、ローカルの中継か TLS のリバースプロキシを置いてください。署名は生のボディに対して検証し、5 分以上ずれたタイムスタンプは拒否します。完全な Node.js の受信側の例です。

```js
import { createServer } from 'node:http';
import { createHmac, timingSafeEqual } from 'node:crypto';

const SECRET = process.env.VALKYR_WEBHOOK_SECRET;

function verify(header, raw, secret, now = Date.now()) {
  let t = null;
  const sigs = [];
  for (const part of header.split(',')) {
    const [k, v] = part.split('=', 2);
    if (k === 't') t = v;
    else if (k === 'v1') sigs.push(Buffer.from(v, 'hex'));
  }
  if (t === null || Math.abs(now - Number(t)) > 5 * 60 * 1000) return false;
  const want = createHmac('sha256', secret).update(`${t}.`).update(raw).digest();
  return sigs.some((s) => s.length === want.length && timingSafeEqual(s, want));
}

createServer((req, res) => {
  const chunks = [];
  req.on('data', (c) => chunks.push(c));
  req.on('end', () => {
    const raw = Buffer.concat(chunks);
    if (!verify(req.headers['valkyr-signature'] ?? '', raw, SECRET)) {
      res.writeHead(401).end();
      return;
    }
    console.log(req.headers['valkyr-event'], raw.toString().slice(0, 160));
    res.writeHead(204).end();
  });
}).listen(9000, '127.0.0.1');
```

Rust では `valkyr_server::verify_signature` を使います。シェルからは `valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F` です。他の言語については [Webhook](https://kwy404.github.io/valkyr/docs/webhooks.html) をご覧ください。

<a id="client-sdk-and-privacy"></a>
## クライアント SDK とプライバシー

`valkyr-client` は任意のクライアント側の半分です。ゲームは `ClientSession` を作成し、自分のゲームサーバーを通じて `Hello` (セッションごとのランダムな ed25519 鍵、ビルドのハッシュ、マニフェストのルート) を送り、サーバーからの各 `Challenge` に署名付きの `Heartbeat` で応答します。サーバーは `SessionVerifier` で、署名、ノンス、カウンター、鍵のローテーション、ビルドの許可リスト、マニフェストのルート、時計の速度をチェックします。問題や発生した信号は重みの低い `client` の証拠になり、それだけで判定になることはありません。メモリ編集への対策として、`Protected<T>` の値と `Canary` のおとりも提供します。

このクレートに `unsafe` コードはありません (わずかな OS の呼び出しは監査済みの `valkyr-sys` にあり、これは現在のプロセスしか見ません)。コードを注入せず、他のプロセスを開いたり読んだりせず、ドライバーをインストールせず、ゲームがマニフェストに記載したファイル以外はスキャンしません。モジュールとオーバーレイのチェックはオプトインで、送るのはハッシュだけです。すべてのフィールド、サーバーが保存するもの、その保持期間の正確な一覧は [PRIVACY.md](PRIVACY.md) にあります。ガイド: [クライアント SDK](https://kwy404.github.io/valkyr/docs/client-sdk.html)、例: [`crates/valkyr-client/examples/heartbeat.rs`](crates/valkyr-client/examples/heartbeat.rs)。

<a id="installers-and-packages"></a>
## インストーラーとパッケージ

- **セットアップアプリ** (`valkyr-setup-*`): ユーザーモードで動く専用のインストーラーです (管理者権限、ドライバー、サービスは不要)。選んだコンポーネント (サーバー、CLI、SDK) だけをダウンロードし、バイナリに組み込まれた鍵でリリースマニフェストの ed25519 署名を検証し、すべてのファイルの SHA-256 をチェックし、受領記録を残すので、修復、更新、アンインストールはそのファイルだけに作用します。英語、ポルトガル語、スペイン語、日本語に対応しています。
- **ネイティブパッケージ:** Windows ではユーザー単位の MSI (`%LOCALAPPDATA%\Programs\valkyr`、`bin` をユーザーの PATH に追加)、macOS では `.pkg` と `.dmg`、Linux では `.deb` と `.rpm` (強化した systemd ユニット付き、有効化はしない) と AppImage です。
- **アーカイブ:** Windows ではポータブルな zip、それ以外では tarball で、それぞれに `valkyr`、`valkyr-server`、`lib/` の `valkyr-ffi` ライブラリ、`include/` の `valkyr.h` が含まれます。
- **コンテナ:** `linux/amd64` と `linux/arm64` 向けの `ghcr.io/kwy404/valkyr-server`。distroless、非 root、ポート 7420、ボリューム `/var/lib/valkyr` です。
- **検証:** すべてのアセットに対する `SHA256SUMS`、`manifest.json` と `manifest.json.sig`、そして GitHub のビルド来歴の証明 (`gh attestation verify <file> --repo kwy404/valkyr`)。Authenticode と Apple の公証は、署名用のシークレットが設定されている場合に実行されます。

アセットの一覧: [`packaging/ASSETS.md`](packaging/ASSETS.md)、署名: [`packaging/SIGNING.md`](packaging/SIGNING.md)。

<p align="center"><img src="docs/assets/installer/04-components.png" alt="コンポーネント選択のステップにある valkyr セットアップアプリ" width="640"></p>

<a id="benchmarks"></a>
## ベンチマーク

`cargo bench -p valkyr-core --bench tick`: プレイヤーごと、サーバーティックごとの `Engine::ingest` の実時間です。リリースビルド、シングルスレッド、30 秒の実行 3 回のうち最良の値で、AMD Ryzen 7 7800X3D (8 コア、16 スレッド)、RAM 16 GB、Windows 10 で測定しました。プレイヤーは壁 4 枚、箱 13 個、遮蔽物 6 個のあるアリーナを円を描いて移動し、ティックごとに 1 フレームを送り、およそ 2 秒に 1 回射撃します。

| プレイヤー数 | 32 Hz | 64 Hz |
|---:|---:|---:|
| 10 | 4.8 us | 6.3 us |
| 32 | 13.2 us | 17.2 us |
| 64 | 33.2 us | 34.9 us |

情報とエイムの分析はすべての敵を見るので、プレイヤーあたりのコストはプレイヤー数とともに増えます。64 Hz で 64 人のサーバーは、ティックごとに 1 コアのおよそ 2.2 ms を使います。10 人で 120 秒のマッチを丸ごとシミュレーションして判定するのに、およそ 30 ms かかります。

<a id="compatibility"></a>
## 互換性

| | |
|---|---|
| Rust | MSRV 1.87 (edition 2021)。CI は Linux、Windows、macOS で stable を、Linux で 1.87 を実行 |
| サーバーと CLI | Windows x64 と arm64、macOS Apple シリコンと Intel、Linux x64 と arm64 (glibc)、amd64 と arm64 向けのコンテナ |
| クライアントの信号 (`valkyr-sys`) | Windows、Linux、macOS でのデバッガーのチェック。x86 と x86_64 での CPUID によるハイパーバイザービット。Windows x86_64 でのハードウェアブレークポイント。Windows でのオーバーレイウィンドウ。Windows と Linux でのモジュール一覧とコードセクション。プラットフォームにないチェックは `unsupported` を報告 |
| エンジン | C ABI または HTTP を通じてあらゆるエンジン。C、C++ (Unreal)、C# (Unity、.NET Framework 4.8.1 でテスト済み)、GDScript (Godot 4、未テスト) のバインディング |
| ストレージ | SQLite (既定)、PostgreSQL、または JSON ファイル |

<a id="workspace-layout"></a>
## ワークスペースの構成

| パス | クレート | 役割 |
|---|---|---|
| [`crates/valkyr-core`](crates/valkyr-core) | `valkyr-core` | 検出エンジン: イベント、検出器、エイムモデル、信頼台帳、ポリシー、カリング、リプレイ、レビューボード、アカウントチェック |
| [`crates/valkyr-client`](crates/valkyr-client) | `valkyr-client` | 任意のクライアント用ヘルパー: ハートビートのプロトコル、セッション、整合性マニフェスト、保護された値、改ざん信号 |
| [`crates/valkyr-sys`](crates/valkyr-sys) | `valkyr-sys` | クライアントのわずかな監査済み OS 呼び出し。現在のプロセスのみ |
| [`crates/valkyr-ffi`](crates/valkyr-ffi) | `valkyr-ffi` | C ABI (`cdylib`、`staticlib`) と `include/valkyr.h` |
| [`crates/valkyr-server`](crates/valkyr-server/README.md) | `valkyr-server` | サービスと `valkyr` CLI: HTTP API、モデレーション、陪審、Webhook、ストレージ、メトリクス |
| [`examples/sim`](examples/sim/RESULTS.md) | `valkyr-sim` | 決定論的なマッチシミュレーターと評価 |
| [`tools/valkyr-train`](tools/valkyr-train/README.md) | `valkyr-train` | シーケンスのエイムモデルのシード付きトレーナーと評価器 |
| [`installer`](installer) | `valkyr-installer` | ユーザーモードで動く専用のセットアップアプリ |
| [`bindings`](bindings) | | C、C++、C#、Godot のバインディングと例 |
| [`integrations`](integrations/README.md) | | 既存のゲーム向けのサーバー側ブリッジ |
| [`packaging`](packaging) | | MSI、pkg、dmg、deb、rpm、AppImage、コンテナ、systemd のファイル |
| [`docs`](docs) | | Web サイト、`openapi.json`、JSON Schema、設定例、評価データ |
| [`site`](site)、[`scripts`](scripts) | | Web サイトのソースとビルドスクリプト |
| [`guard`](guard/README.md) | | 任意のクライアント層: トレイアプリ、ローカルエージェント、リアルタイムスキャナー、任意のカーネルセンサー (Windows KMDF、Linux eBPF) |
| [`plugins`](plugins/README.md) | | GTA V ロールプレイ (ESX、QBCore、vRP)、Minecraft、サバイバルゲーム、リーグを含む 46 のゲームとエンジン向けの既製インテグレーション |
| [`dashboard`](dashboard/README.md) | | サーバー不要のデモモードを備えた運営者向け管理パネル |

<a id="faq"></a>
## FAQ

**valkyr にはカーネルドライバーや管理者権限が必要ですか?**
いいえ。valkyr のコア、サーバー、クライアント SDK、インストーラーはユーザーモードで動きます。唯一のカーネルコンポーネントは、別のオプトインのプロジェクトである valkyr-guard にあります。

**チーターはクライアント SDK を回避できますか?**
できます。それは想定どおりです。プレイヤーのマシン上にあるものは、その所有者なら変更できます。クライアント層は手軽なチートのコストを上げてヒントを加えるだけで、判断はサーバーが自分で観測したものから下します。

**プレイヤーを自動で BAN しますか?**
永久 BAN はしません。初期状態で最も強い自動アクションは一時的な制限で、処分を伴うアクションには 2 つの独立したルールが必要です。確信が持てるまで、すべてを `log` か `review` にとどめておくこともできます。

**ウォールハックは検出できますか?**
評価が示すとおり、統計ではほとんど検出できません。有効な防御は、プレイヤーに見えないものをクライアントが受け取らないようにするサーバー側のカリングと、ESP に対するおとりです。

**精度はどのくらいですか?**
[評価](#evaluation)をご覧ください。再現可能なシミュレーションから得た、チートごとの検出率と正規プレイヤーのマッチ 1000 件あたりの誤検知を、その限界とともに公開しています。

**どのエンジンやゲームに対応していますか?**
サーバーがイベントを送れるあらゆるゲームです。Rust はプロセス内で、C、C++、C# は C ABI を通じて、それ以外はすべて HTTP を通じて対応します。[エンジンと連携](#engines-and-integrations)をご覧ください。

**プレイヤーについてどんなデータを収集しますか?**
サーバーがすでに持っているゲームプレイイベントと、クライアント SDK を組み込んだ場合に限り、[PRIVACY.md](PRIVACY.md) に記載したフィールドです。

**セルフホストできますか? ホスティングサービスはありますか?**
セルフホストで使います。1 つのバイナリか 1 つのコンテナで、既定では SQLite を使います。ホスティングサービスはありません。

**クライアント型アンチチートの代わりになりますか?**
補完するものです。[valkyr だけでは足りない場合](#when-valkyr-is-not-enough)をご覧ください。

<a id="website"></a>
## Web サイト

Web サイトは [Monsoon](https://github.com/kwy404/monsoon)、[Voodoo.js](https://github.com/kwy404/Voodoo.js)、[glyphfox](https://github.com/kwy404/glyphfox) で構築しています。ソースは [`site/`](site)、ジェネレーターは [`scripts/build-site.mjs`](scripts/build-site.mjs) にあり、出力は [`docs/`](docs) から配信しています。

<a id="contributing-and-security"></a>
## コントリビューションとセキュリティ

[CONTRIBUTING.md](CONTRIBUTING.md) と [CHANGELOG.md](CHANGELOG.md) をご覧ください。脆弱性は、[SECURITY.md](SECURITY.md) に記載の方法で非公開で報告してください。

<a id="license"></a>
## ライセンス

次のいずれかのライセンスで提供します。

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

どちらを選ぶかは利用者の任意です。明示的に別段の定めをしない限り、あなたが作品に含めることを意図して提出したコントリビューションは、Apache-2.0 ライセンスの定義に従い、追加の条件なしに上記のデュアルライセンスで提供されるものとします。

Copyright 2026 Alexandre Kohler.

<a id="trademarks"></a>
## 商標

ゲーム、エンジン、プラットフォームの名前はそれぞれの所有者に帰属し、互換性の説明のためにのみ使用しています。valkyr はそれらのいずれとも提携しておらず、承認や後援も受けていません。
