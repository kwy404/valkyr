//! The network: architecture, initialization and hand written backward
//! passes for the layer types of `valkyr_core::seq::Layer`. The forward
//! pass is the one valkyr-core runs at inference time, so training and
//! serving compute the same function.

use crate::rng::Rng;
use valkyr_core::seq::{Layer, NUM_CHANNELS, WINDOW_LEN};

/// Filters per convolution.
pub const WIDTH: usize = 16;
/// Units of the hidden dense layer.
pub const HIDDEN: usize = 16;

fn conv(rng: &mut Rng, input: usize, output: usize, kernel: usize, dilation: usize) -> Layer {
    // He uniform initialization.
    let fan_in = (input * kernel) as f64;
    let lim = (6.0 / fan_in).sqrt();
    Layer::Conv1d {
        input,
        output,
        kernel,
        dilation,
        weights: (0..output * input * kernel)
            .map(|_| ((rng.unit() * 2.0 - 1.0) * lim) as f32)
            .collect(),
        bias: vec![0.0; output],
    }
}

fn dense(rng: &mut Rng, input: usize, output: usize, gain: f64) -> Layer {
    let lim = gain * (6.0 / input as f64).sqrt();
    Layer::Dense {
        input,
        output,
        weights: (0..output * input)
            .map(|_| ((rng.unit() * 2.0 - 1.0) * lim) as f32)
            .collect(),
        bias: vec![0.0; output],
    }
}

/// The sequence aim network with seeded random weights:
/// conv(15->16, k5) relu pool2, conv(16->16, k5, dilation 2) relu pool2,
/// conv(16->16, k3, dilation 2) relu, mean and max over time, dense 32->16
/// relu, dense 16->1. The receptive field of the last convolution covers
/// about 52 ticks of the 80 tick window.
pub fn architecture(seed: u64) -> Vec<Layer> {
    let mut rng = Rng::new(seed ^ 0x5EC0_0001);
    vec![
        conv(&mut rng, NUM_CHANNELS, WIDTH, 5, 1),
        Layer::Relu,
        Layer::AvgPool { size: 2 },
        conv(&mut rng, WIDTH, WIDTH, 5, 2),
        Layer::Relu,
        Layer::AvgPool { size: 2 },
        conv(&mut rng, WIDTH, WIDTH, 3, 2),
        Layer::Relu,
        Layer::GlobalAvgMax,
        dense(&mut rng, 2 * WIDTH, HIDDEN, 1.0),
        Layer::Relu,
        dense(&mut rng, HIDDEN, 1, 0.5),
    ]
}

/// Total number of parameters.
pub fn param_count(layers: &[Layer]) -> usize {
    layers.iter().map(Layer::parameters).sum()
}

/// Copies every parameter into one flat vector (weights then bias, layer
/// by layer).
pub fn flatten(layers: &[Layer]) -> Vec<f32> {
    let mut v = Vec::with_capacity(param_count(layers));
    for l in layers {
        if let Layer::Conv1d { weights, bias, .. } | Layer::Dense { weights, bias, .. } = l {
            v.extend_from_slice(weights);
            v.extend_from_slice(bias);
        }
    }
    v
}

/// Writes a flat vector back into the layers.
pub fn unflatten(layers: &mut [Layer], v: &[f32]) {
    let mut off = 0;
    for l in layers.iter_mut() {
        if let Layer::Conv1d { weights, bias, .. } | Layer::Dense { weights, bias, .. } = l {
            let n = weights.len();
            weights.copy_from_slice(&v[off..off + n]);
            off += n;
            let m = bias.len();
            bias.copy_from_slice(&v[off..off + m]);
            off += m;
        }
    }
}

/// Mask of the flat parameters that get weight decay (weights, not
/// biases).
pub fn decay_mask(layers: &[Layer]) -> Vec<bool> {
    let mut v = Vec::new();
    for l in layers {
        if let Layer::Conv1d { weights, bias, .. } | Layer::Dense { weights, bias, .. } = l {
            v.extend(std::iter::repeat(true).take(weights.len()));
            v.extend(std::iter::repeat(false).take(bias.len()));
        }
    }
    v
}

/// Activations of one forward pass, reused between samples.
#[derive(Default)]
pub struct Work {
    acts: Vec<Vec<f32>>,
    shapes: Vec<(usize, usize)>,
    dy: Vec<f32>,
    dx: Vec<f32>,
}

/// Forward pass on a normalized input; keeps the activations in `w`.
pub fn forward(layers: &[Layer], x: &[f32], w: &mut Work) -> f32 {
    if w.acts.len() != layers.len() + 1 {
        w.acts = vec![Vec::new(); layers.len() + 1];
        w.shapes = vec![(0, 0); layers.len() + 1];
    }
    w.acts[0].clear();
    w.acts[0].extend_from_slice(x);
    let (mut c, mut t) = (NUM_CHANNELS, WINDOW_LEN);
    w.shapes[0] = (c, t);
    for (k, l) in layers.iter().enumerate() {
        let (lo, hi) = w.acts.split_at_mut(k + 1);
        l.forward(&lo[k], c, t, &mut hi[0]);
        (c, t) = l.output_shape(c, t).expect("valid architecture");
        w.shapes[k + 1] = (c, t);
    }
    w.acts[layers.len()][0]
}

/// Backward pass for the output gradient `dlogit`; adds parameter
/// gradients into `grads` (flat layout of [`flatten`]).
pub fn backward(layers: &[Layer], w: &mut Work, dlogit: f32, grads: &mut [f32]) {
    // Offsets of each layer's parameters in the flat vector.
    let mut offs = Vec::with_capacity(layers.len());
    let mut off = 0;
    for l in layers {
        offs.push(off);
        off += l.parameters();
    }
    w.dy.clear();
    w.dy.push(dlogit);
    for k in (0..layers.len()).rev() {
        let x = &w.acts[k];
        let (c, t) = w.shapes[k];
        let need_dx = k > 0;
        w.dx.clear();
        w.dx.resize(c * t, 0.0);
        let dy = &w.dy;
        let dx = &mut w.dx;
        match &layers[k] {
            Layer::Conv1d {
                input,
                output,
                kernel,
                dilation,
                weights,
                ..
            } => {
                let g = &mut grads[offs[k]..offs[k] + layers[k].parameters()];
                let nw = output * input * kernel;
                let pad = dilation * (kernel - 1) / 2;
                for o in 0..*output {
                    let dyo = &dy[o * t..(o + 1) * t];
                    g[nw + o] += dyo.iter().sum::<f32>();
                    for i in 0..*input {
                        let xi = &x[i * t..(i + 1) * t];
                        for j in 0..*kernel {
                            let off = (j * dilation) as isize - pad as isize;
                            let lo = (-off).max(0) as usize;
                            let hi = (t as isize - off).min(t as isize).max(0) as usize;
                            if lo >= hi {
                                continue;
                            }
                            let a = (lo as isize + off) as usize;
                            let b = (hi as isize + off) as usize;
                            let src = &xi[a..b];
                            let gw: f32 = dyo[lo..hi].iter().zip(src).map(|(p, q)| p * q).sum();
                            let wi = (o * input + i) * kernel + j;
                            g[wi] += gw;
                            if need_dx {
                                let wv = weights[wi];
                                for (d, s) in dx[i * t + a..i * t + b].iter_mut().zip(&dyo[lo..hi])
                                {
                                    *d += wv * s;
                                }
                            }
                        }
                    }
                }
            }
            Layer::Relu => {
                for ((d, s), v) in dx.iter_mut().zip(dy.iter()).zip(x) {
                    *d = if *v > 0.0 { *s } else { 0.0 };
                }
            }
            Layer::AvgPool { size } => {
                let to = t / size;
                let k = 1.0 / *size as f32;
                for ch in 0..c {
                    for s in 0..to {
                        let v = dy[ch * to + s] * k;
                        for q in 0..*size {
                            dx[ch * t + s * size + q] = v;
                        }
                    }
                }
            }
            Layer::GlobalAvgMax => {
                let k = 1.0 / t as f32;
                for ch in 0..c {
                    let xc = &x[ch * t..(ch + 1) * t];
                    let ga = dy[ch] * k;
                    dx[ch * t..(ch + 1) * t].iter_mut().for_each(|d| *d = ga);
                    let mut best = 0;
                    for (s, v) in xc.iter().enumerate() {
                        if *v > xc[best] {
                            best = s;
                        }
                    }
                    dx[ch * t + best] += dy[c + ch];
                }
            }
            Layer::Dense {
                input,
                output,
                weights,
                ..
            } => {
                let g = &mut grads[offs[k]..offs[k] + layers[k].parameters()];
                let nw = output * input;
                for o in 0..*output {
                    let d = dy[o];
                    g[nw + o] += d;
                    for i in 0..*input {
                        g[o * input + i] += d * x[i];
                        dx[i] += weights[o * input + i] * d;
                    }
                }
            }
        }
        std::mem::swap(&mut w.dy, &mut w.dx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finite difference check of the backward pass on a few parameters.
    #[test]
    fn gradients_match_finite_differences() {
        let mut layers = architecture(3);
        let mut rng = Rng::new(9);
        let x: Vec<f32> = (0..NUM_CHANNELS * WINDOW_LEN)
            .map(|_| (rng.unit() * 2.0 - 1.0) as f32)
            .collect();
        let mut w = Work::default();
        forward(&layers, &x, &mut w);
        let mut g = vec![0f32; param_count(&layers)];
        backward(&layers, &mut w, 1.0, &mut g);
        let base = flatten(&layers);
        let n = base.len();
        let mut checked = 0;
        for idx in [0, 7, 400, 1300, 2600, 3200, n - 20, n - 1] {
            let h = 1e-2f32;
            let mut p = base.clone();
            p[idx] += h;
            unflatten(&mut layers, &p);
            let up = forward(&layers, &x, &mut w);
            p[idx] -= 2.0 * h;
            unflatten(&mut layers, &p);
            let dn = forward(&layers, &x, &mut w);
            unflatten(&mut layers, &base);
            let num = (up - dn) / (2.0 * h);
            let tol = 2e-2 * (1.0 + num.abs().max(g[idx].abs()));
            assert!(
                (num - g[idx]).abs() < tol,
                "param {}: numeric {} analytic {}",
                idx,
                num,
                g[idx]
            );
            checked += 1;
        }
        assert_eq!(checked, 8);
        assert_eq!(param_count(&layers), 3841);
    }
}
