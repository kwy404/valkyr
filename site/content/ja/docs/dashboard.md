---
title: ダッシュボード
description: valkyr-dashboard は、ライブマッチ、信頼度、レビュー、BAN、ルール、連携、Webhook を扱う運営者パネルで、1 つの静的ページとして作られています。
---

valkyr-dashboard は valkyr-server の運営者パネルです。サーバーの隣でホストするか、ディスクから直接開く静的ページです。`read` キー (モデレーションには `moderator` キー) で HTTP API と通信し、独自のサーバーには何も保存せず、英語、ポルトガル語、スペイン語、日本語で、ダークとライトのテーマで動作します。

<div class="browser"><div class="browser-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><span class="browser-url">valkyr-dashboard / overview</span></div><div class="browser-view"><img class="only-dark" src="../assets/screens/overview-dark.webp" alt="オンラインのプレイヤー、ライブマッチ、1 分あたりの検出、アラートを表示した valkyr-dashboard の概要画面" width="1200" height="1250" loading="lazy"><img class="only-light" src="../assets/screens/overview-light.webp" alt="ライトテーマの valkyr-dashboard の概要画面" width="1200" height="1250" loading="lazy"></div></div>

## 画面

| 画面 | できること |
|---|---|
| 概要 | オンラインのプレイヤー、ライブマッチ、1 分あたりの検出、信頼度の分布、最新のアラート。 |
| ライブマッチ | 進行中のすべてのマッチと、そのプレイヤー、最新のフラグ。 |
| レビューキュー | 証拠バンドル、リプレイのウィンドウ、陪審の投票を含む案件。 |
| プレイヤープロフィール | 信頼度の推移、ルールと数値付きのすべての判定、関連アカウント、ステータス。 |
| BAN と異議申し立て | スコープ付きの BAN、BAN ウェーブ、判断待ちの異議申し立て。 |
| 検出とルール | すべてのルール、その重み、発火した頻度。 |
| 保護層 | ゲームが求める保護層と、それぞれを使っているプレイヤーの数。 |
| 連携 | 接続しているゲームサーバーとブリッジ。 |
| Webhook とアラート | イベントの種類ごとの署名付き Webhook と配信履歴。 |
| API キーとチーム | キー、ロール、陪審員。 |

ホームページのスクリーンショットは、組み込みのデモデータで動かしたダッシュボードです。

## ライブ更新

`GET /v1/stream` は、新しい判定、アクション、モデレーションの記録、Guard の信号を Server-Sent Events で送るので、パネルはポーリングなしで更新されます。遅いクライアントはサーバーを遅くする代わりに最も古いイベントを失い、代わりに `stream.dropped` イベントを受け取ります。

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream
