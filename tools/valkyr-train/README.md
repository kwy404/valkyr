# valkyr-train

Regenerates the sequence aim model bundled in valkyr-core
(`crates/valkyr-core/models/aim-seq.json`), the drift reference
(`crates/valkyr-core/models/drift-reference.json`) and the held out
evaluation (`docs/data/ml-eval.json`). Not published; it is a workspace
member but not a default member, so plain `cargo build` skips it.

```text
cargo run -p valkyr-train --release -- --seed 20261204
```

The run is deterministic: the same seed gives a byte identical model on any
thread count (gradients are summed over a fixed number of chunks in a fixed
order). On a 16 thread desktop the full run takes about 35 to 85 s after
the build (data about 12 s, training about 22 s at full parallelism); the
release build itself takes about a minute the first time.

## Options

| option | meaning |
| --- | --- |
| `--seed N` | base seed (default 20261204, the bundled model) |
| `--labels FILE` | add reviewer labelled recordings to the training split |
| `--threads N` | worker threads (does not change the result) |
| `--quick` | tiny data and two epochs, for smoke tests |
| `--out DIR` | write the three files to DIR instead of the repository |
| `--no-write` | print the summary only |

## Data

Simulated matches from `examples/sim` are played through the real engine
with window capture on. Every window (64 ticks before and 16 after a shot or
a target acquisition, 15 channels) is labelled by the simulator's ground
truth; cheater windows from before the cheat was switched on are dropped.
Train, validation and test use disjoint seed ranges derived from the base
seed. The test split also holds honest only matches and mixed matches with
every simulated cheat, so false positives are measured on 1408 honest
player matches and the per cheat type rates cover non aim cheats too.

## Reviewer labels

`--labels FILE` takes a JSON array, recordings relative to the file:

```json
[
  {"recording": "rec/match-0012.json", "player": 7, "label": "cheat"},
  {"recording": "rec/match-0012.json", "player": 3, "label": "clean"}
]
```

`valkyr_core::learning::LabelStore` builds this file from review outcomes
(gold labels first, otherwise juror votes weighted by juror accuracy).
Optional fields `confidence`, `gold` and `case` are accepted and ignored by
the trainer except that labels below the store's minimum confidence are
never exported.

## Model

A small 1D convolutional network (three dilated convolutions with ReLU and
pooling, global average and max pooling, two dense layers, 3841 weights).
It is trained with hand written backward passes, Adam, seeded mini batches
and early stopping on the validation loss, then Platt calibrated with class
balanced weights so a window's calibrated log odds read as a likelihood
ratio. The per match aggregate (mean of the clipped top windows) and its
threshold are chosen on validation player matches: the threshold sits a
margin above the most suspicious honest validation player.
