---
title: コミュニティレビュー
description: valkyr のレビュー陪審の仕組み。案件の割り当て、非公開の投票、陪審員の正確さ、特別多数による判定、共謀の検出。
---

機械が判断するには明確さが足りない案件もあります。valkyr-server は、多くのコミュニティがすでに手作業で行っているように、そうした案件を信頼できるプレイヤーの陪審にかけられます。管理の手間は valkyr が引き受けます。

## 案件の流れ

1. 証拠バンドルとともに案件が開かれます。バンドルには、フラグ、信頼度の説明、ゲームが添付したリプレイ ID が含まれます。案件はゲームまたはモデレーターが `POST /v1/review/cases` で開くほか、`appeal_jury` が有効なら異議申し立てごとに開かれます。
2. ボードが `jurors_per_case` 人の陪審員を割り当てます。疑似ランダムですが決定論的で、すでに `max_open_cases_per_juror` 件の未処理案件を持つ陪審員は飛ばされます。
3. 陪審員は `cheating`、`clean`、`unsure` のいずれかに投票します。票は案件が閉じるまで非公開なので、誰も多数派に流されません。
4. `min_votes` 票が集まると、案件を閉じられます。判定には重み付きの `supermajority` が必要です。

## 重み付けと正確さ

各票は、ゲームがその陪審員に与えている信頼度と、測定された陪審員の正確さで重み付けされます。正確さは、答えがわかっている案件と、決定的な判定から学習します。新しい陪審員は、正確さが考慮されるまでに `accuracy_grace` 件の猶予があります。`min_juror_accuracy` を下回った陪審員は割り当てられなくなります。

## 共謀

ボードは、多数派に反して何度も一緒に投票する陪審員のペア (共有した案件が少なくとも `collusion_min_shared` 件) を報告します。これは組織的な票操作によくある兆候です。`GET /v1/review/collusion` をご覧ください。

## 陪審員向け

陪審員は、自分の陪審員 ID に紐付いた `review` ロールのキーを使います。組み込みの `/review` ページと CLI のどちらも使えます。

```sh
valkyr review list --juror 1
valkyr review show 42 --juror 1
valkyr review vote 42 cheating --juror 1
```

## 設定

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review
