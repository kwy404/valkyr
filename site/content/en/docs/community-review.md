---
title: Community review
description: How the valkyr review jury works: case assignment, hidden votes, juror accuracy, supermajority verdicts and collusion detection.
---

Some cases are not clear enough for a machine. valkyr-server can put them in front of a jury of trusted players, the way many communities already do by hand, with the bookkeeping done for you.

## How a case flows

1. A case is opened with an evidence bundle: the flags, the trust explanation and any replay ids your game attaches. Cases are opened by your game or your moderators with `POST /v1/review/cases`, and for every appeal when `appeal_jury` is on.
2. The board assigns a jury of `jurors_per_case` jurors, pseudo random but deterministic, skipping jurors who already have `max_open_cases_per_juror` open cases.
3. Jurors vote `cheating`, `clean` or `unsure`. Votes stay hidden until the case closes, so nobody follows the crowd.
4. When `min_votes` votes are in, the case can close. A verdict needs a weighted `supermajority`.

## Weighting and accuracy

Each vote is weighted by the trust your game gives the juror and by the juror's measured accuracy. Accuracy is learned from cases with a known answer and from decisive verdicts. New jurors get `accuracy_grace` cases before accuracy counts; jurors below `min_juror_accuracy` stop being assigned.

## Collusion

The board reports pairs of jurors who keep voting together against the majority (at least `collusion_min_shared` shared cases), a common sign of brigading. See `GET /v1/review/collusion`.

## For jurors

Jurors use a key with the `review` role, bound to their juror id. The built in page at `/review` and the CLI both work:

```sh
valkyr review list --juror 1
valkyr review show 42 --juror 1
valkyr review vote 42 cheating --juror 1
```

## Settings

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review
