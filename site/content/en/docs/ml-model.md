---
title: ML model
description: The two learned aim models in valkyr-core, what they read, how they were trained and evaluated, and how the trust ledger combines them with the rules.
---

valkyr has two learned aim models. Both run in plain Rust inside `valkyr-core`, both are deterministic, and both produce flags with evidence like every other rule.

## aim.model: logistic regression on engagement statistics

For every engagement (a target becomes visible, the player aims, maybe shoots) the engine computes summary features: peak angular speed, how fast the error to the target closes, overshoot, time to first shot and more. A logistic regression turns them into a probability.

@gen model-numbers

The features and their weights:

@gen model-features

## aim.seq: a sequence model on the raw view movement

Summary statistics lose the shape of the movement. `aim.seq` reads it directly.

1. **Every server tick becomes one row** of 15 inputs: yaw and pitch rates, angular speed and acceleration, the distance from the mouse grid, the signed angle to the nearest visible enemy per axis, its total and its rate, the angle in units of the enemy's size, visibility, whether the view is on the target, the time since the enemy appeared, shots and claimed hits.
2. **A window around each engagement.** 64 ticks before and 16 after each shot or target acquisition.
3. **A small 1D temporal convolution network** scores the window. The architecture, weights, normalization and calibration live in one versioned JSON file.
4. **Calibrated, aggregated, never alone.** Window scores are calibrated with Platt scaling fitted on held out data, clipped, and aggregated per player and match. The rule needs a minimum number of windows before it can fire.
5. **Explained.** The evidence lists the top windows and the inputs that mattered most: how much the score drops when one input is replaced by its training mean.

### Held out results

The trainer `valkyr-train` builds the data set from seeded simulated matches, trains, picks the aggregation threshold on a validation split and evaluates on seeds it never saw.

@gen seq-fp

## The ensemble

`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier` and `aim.reaction` all measure the same engagements. Counting them as five independent witnesses would be wrong, so the trust ledger groups them: the strongest signal plus half of each of the others, capped at 4.5 log odds. The group counts as one source for enforcement, so a kick still needs a second, different kind of evidence such as movement, information or economy.

## What the models cannot see

- A cheat that only gives information (a radar on a second screen) with perfectly human aim.
- Assists so weak that they stay inside the honest distribution. They also give little advantage.
- Anything outside the telemetry your server sends.

That is why the rules, culling and decoys matter as much as the models. See the [threat model](doc:threat-model).

## Retraining

`tools/valkyr-train` is seeded and reproducible:

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Reviewed jury cases can be fed back as labels, and a drift monitor compares live feature distributions with the training reference.
