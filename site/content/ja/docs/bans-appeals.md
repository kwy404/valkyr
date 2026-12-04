---
title: BAN と異議申し立て
description: valkyr-server の警告、キック、スコープ付きの一時 BAN と永久 BAN、シャドウ BAN、BAN ウェーブ、異議申し立てと、それぞれの API 呼び出しと Webhook。
---

valkyr は推奨し、決めるのはあなたです。信頼台帳がアクションを生成し、valkyr-server のモデレーション層がそれを (あるいはモデレーターの判断を)、プレイヤーが確認して異議を申し立てられる記録に変えます。

## パイプライン

1. **判定。** エンジンがポリシーに基づいてアクションに至ります。アクションはアクションフィード (`GET /v1/actions`) と、`verdict` および `action` の Webhook に送られます。
2. **レビュー。** 判断が難しい案件 (`review`) はモデレーターか[コミュニティ陪審](doc:community-review)に回ります。
3. **処分。** ポリシー (`[bans] auto`) またはモデレーターによって、警告、キック、BAN の記録が作成されます。
4. **異議申し立て。** プレイヤーは 1 件の申し立て文を提出し、モデレーターか陪審が判断します。

各ステップで監査ログが書き込まれ、Webhook が発行されます。

## 記録

| 記録 | エンドポイント | Webhook |
|---|---|---|
| 警告 | `POST /v1/warnings` | `warning` |
| キック | `POST /v1/kicks` | `kick` |
| BAN | `POST /v1/bans`、`GET /v1/bans`、`GET` と `DELETE /v1/bans/{ban_id}` | `ban.created`、`ban.activated`、`ban.updated`、`ban.revoked`、`ban.expired` |
| 異議申し立て | `POST /v1/bans/{ban_id}/appeals`、`GET /v1/appeals`、`POST /v1/appeals/{appeal_id}/decision` | `appeal.filed`、`appeal.decided` |
| BAN ウェーブ | `GET /v1/waves`、`POST /v1/waves/run` | `wave.executed` |
| ステータス | `GET /v1/players/{player}/standing` | |

モデレーションのエンドポイントには `moderator` ロールを持つキーが必要です。すべての BAN には、その根拠となった証拠が付きます。ルール ID、要約、そして当時の信頼度の説明です。

## スコープ

BAN は、そのスコープの中でだけ適用されます。

- `global` はあらゆる場所に適用されます。
- `game:<id>`、`server:<id>`、`league:<id>` は、ゲームサーバーがそのスコープを問い合わせたときに適用されます。

ゲームサーバーは、自分が属するスコープを指定してプレイヤーのステータスを確認します。たとえば `?scope=game:arena,server:eu-1,league:spring` です。こうすれば 1 つの valkyr-server でネットワーク全体をモデレートでき、サーバー BAN、ゲーム BAN、リーグ BAN を並べて扱えます。

## 自動 BAN

`[bans] auto` は、人を介さずにポリシーが作成できる最も強い BAN を設定します。

| 値 | 効果 |
|---|---|
| `off` | ポリシーの決定から BAN は作成されません。Webhook とアクションキューには引き続き届きます。 |
| `shadow` | 最大でシャドウ BAN まで。プレイヤーはプレイを続けられますが、他の疑わしいプレイヤーとマッチングされます。 |
| `temporary` | 最大で一時 BAN まで (既定)。期間は `auto_duration_secs`、またはポリシーの `restrict_minutes` です。 |
| `permanent` | 人を介さない永久 BAN を許可します。推奨しません。 |

## BAN ウェーブ

チートを検出した瞬間に BAN すると、どの変更が見破られたのかをチート作者に教えてしまいます。ウェーブは効果を遅らせます。

| `wave_mode` | 効果 |
|---|---|
| `off` | すべての BAN が即座に有効になります。 |
| `interval` | キューに入った BAN が `wave_interval_secs` ごとにまとめて有効になります。最大 `wave_jitter_secs` のランダムな揺らぎが加わります。 |
| `delay` | キューに入った各 BAN が、作成から `wave_delay_secs` (と揺らぎ) の後に有効になります。 |

キューに入った BAN は、有効になるまでモデレーターにしか見えません。

## 異議申し立て

BAN されたプレイヤーは、最大 `max_statement_chars` 文字の申し立て文を添えて、異議申し立てを 1 件提出できます。`appeal_jury = true` の場合、すべての異議申し立てで陪審の案件も開かれます。決定 (維持または取り消し) は `appeal.decided` を発行します。取り消された BAN は撤回され、プレイヤーの証拠は監査ログに残ります。

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans
