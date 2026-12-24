// SPDX-License-Identifier: Apache-2.0
//! The app icon as code: a ring closing on a golf ball, with a pulse inside. It is drawn from
//! distances to each shape, so every size is sharp.

type P = (f32, f32);

fn segment(p: P, a: P, b: P) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    (pa.0 - ba.0 * h).hypot(pa.1 - ba.1 * h)
}

fn rounded_square(p: P, half: f32, radius: f32) -> f32 {
    let q = ((p.0 - 0.5).abs() - half + radius, (p.1 - 0.5).abs() - half + radius);
    q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - radius
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

const DEEP: [f32; 3] = [9.0, 26.0, 20.0];
const LIFT: [f32; 3] = [24.0, 62.0, 47.0];
const TRACK: [f32; 3] = [44.0, 84.0, 67.0];
const RING: [f32; 3] = [69.0, 214.0, 155.0];
const BALL: [f32; 3] = [248.0, 251.0, 249.0];
const BEAT: [f32; 3] = [255.0, 198.0, 92.0];

const PULSE: [P; 6] = [(0.29, 0.52), (0.38, 0.52), (0.44, 0.38), (0.53, 0.65), (0.59, 0.52), (0.68, 0.52)];

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// A rounded square on a clear background.
    Rounded,
    /// A full square, for iOS, which rounds it.
    Full,
    /// A full square whose art fits inside Android's round mask.
    Masked,
}

/// RGBA pixels.
pub fn draw(size: u32, shape: Shape) -> Vec<u8> {
    let px = 1.0 / size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let zoom = match shape {
        Shape::Rounded => 1.0,
        Shape::Full => 1.05,
        Shape::Masked => 1.5,
    };
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) * px, (y as f32 + 0.5) * px);
            let cover = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
            let alpha = if shape != Shape::Rounded { 1.0 } else { cover(rounded_square(p, 0.46, 0.21)) };
            let mut c = mix(LIFT, DEEP, (p.0 * 0.45 + p.1) / 1.2);

            let a = ((p.0 - 0.5) * zoom + 0.5, (p.1 - 0.5) * zoom + 0.5);
            let cover = |d: f32| (0.5 - d / (px * zoom)).clamp(0.0, 1.0);
            let (dx, dy) = (a.0 - 0.5, a.1 - 0.5);
            let (radius, width) = (0.3, 0.038);
            let ring = (dx.hypot(dy) - radius).abs() - width;
            c = mix(c, TRACK, cover(ring) * 0.75);
            // The arc starts at the top and runs clockwise almost to the ball.
            let turn = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
            let (from, to) = (1.15, std::f32::consts::TAU - 0.02);
            let cap = |t: f32| (dx - radius * t.sin()).hypot(dy + radius * t.cos()) - width;
            let arc = if (from..=to).contains(&turn) { ring } else { cap(from).min(cap(to)) };
            c = mix(c, RING, cover(arc));

            let beat = PULSE.windows(2).map(|w| segment(a, w[0], w[1])).fold(1.0, f32::min) - 0.021;
            c = mix(c, BEAT, cover(beat));

            let (bx, by) = (0.5 + radius * 0.6_f32.sin(), 0.5 - radius * 0.6_f32.cos());
            let ball = (a.0 - bx).hypot(a.1 - by);
            let shade = ((a.0 - bx + a.1 - by) / 0.16).clamp(0.0, 1.0);
            c = mix(c, DEEP, cover(ball - 0.098) * 0.9);
            c = mix(c, mix(BALL, [196.0, 210.0, 203.0], shade), cover(ball - 0.078));

            out.extend(c.map(|v| v.round() as u8));
            out.push((alpha * 255.0).round() as u8);
        }
    }
    out
}
