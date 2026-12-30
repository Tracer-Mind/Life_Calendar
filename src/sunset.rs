use crate::draw::*;

// A pixel landscape, drawn on a 49-column grid. Every dot is generated locally.
fn ridge(x: f32, points: &[(f32, f32)]) -> f32 {
    for a in points.windows(2) {
        if x <= a[1].0 {
            let t = (x - a[0].0) / (a[1].0 - a[0].0);
            return a[0].1 + t * (a[1].1 - a[0].1);
        }
    }
    points.last().unwrap().1
}

pub fn sunset(d: &mut Draw, bottom: f32, phase: f32) {
    let sx = 7.91;
    let sy = ((bottom - 10.) / 31.).min(8.75);
    let top = (bottom - 31. * sy) * 0.5;
    let dot = |d: &mut Draw, x: f32, y: f32, c: u32| {
        d.fill(
            rect(
                195. + (x - 24.5) * sx + 0.48,
                top + sy * y + 0.48,
                sx - 0.96,
                sy - 0.96,
            ),
            0.3,
            c,
        );
    };
    for (x, y, widths) in [
        (7, 5, &[2, 6, 9][..]),
        (41, 4, &[4, 6, 9, 12][..]),
        (8, 13, &[2, 6][..]),
    ] {
        for (row, w) in widths.iter().enumerate() {
            for i in 0..*w {
                let col = x + i - w / 2;
                dot(
                    d,
                    col as f32,
                    (y + 1 - widths.len() as i32 + row as i32) as f32,
                    0xffdfb8f7,
                );
            }
        }
    }
    for ix in 0..49 {
        let x = ix as f32;
        for iy in 4..31 {
            let y = iy as f32;
            let mut color = None;
            let radius = (x - 24.).hypot(y - 16.2);
            if radius < 10.9 && y < 24. {
                color = Some(0xffff9957);
            }
            let back = ridge(
                x,
                &[
                    (0., 17.),
                    (7., 15.),
                    (15., 21.),
                    (26., 20.),
                    (36., 16.5),
                    (43., 12.6),
                    (48., 15.4),
                ],
            );
            let base = 29.3 - 0.013 * (x - 25.).powi(2);
            if y >= back && y < base {
                color = Some(0xffff96ac);
            }
            let distant = ridge(
                x,
                &[
                    (0., 19.),
                    (13., 18.),
                    (22., 17.),
                    (30., 21.),
                    (37., 21.5),
                    (45., 18.3),
                    (48., 18.),
                ],
            );
            if y >= distant && y < base - 0.2 && !(x > 27. && x < 40. && y < 21.) {
                color = Some(0xffc998f6);
            }
            let hills = ridge(
                x,
                &[
                    (0., 17.7),
                    (6., 14.5),
                    (10., 15.2),
                    (18., 18.8),
                    (24., 22.9),
                    (27., 23.1),
                    (33., 20.6),
                    (36., 21.3),
                    (43., 18.9),
                    (48., 18.2),
                ],
            );
            if y >= hills && y < base {
                color = Some(0xff8249e4);
            }
            if y >= base - 2.0 && y < base + 0.8 {
                let rnd = (ix * 67 + iy * 23 + ix * iy * 7) % 17;
                if rnd % 4 == 0 {
                    color = None;
                } else if rnd % 3 == 0 {
                    color = Some(0xffd699ef);
                }
            }
            if let Some(c) = color {
                dot(d, x, y, c);
            }
        }
    }
    let stars = [
        (15.6, 2., 0xffff779a),
        (31.2, 3.6, 0xffffaa53),
        (37.6, 9.2, 0xffff708b),
        (10.2, 8.7, 0xffffaa60),
    ];
    for (i, (x, y, col)) in stars.into_iter().enumerate() {
        let v = (1.4 * phase + 2.3 * i as f32).sin();
        let s = 5.7 + v * 0.9;
        for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
            d.fill(
                rect(
                    195. + (x - 24.5) * sx + (s + 0.9) * dx,
                    top + y * sy + (s + 0.9) * dy + v * 1.7,
                    s,
                    s,
                ),
                0.3,
                alpha(col, 0.86 + 0.14 * v),
            );
        }
    }
    for (i, (x, y)) in [
        (1, 12),
        (4, 9),
        (6, 11),
        (12, 11),
        (14, 7),
        (18, 5),
        (26, 0),
        (35, 1),
        (33, 7),
        (41, 6),
        (42, 12),
        (46, 11),
        (48, 15),
        (4, 24),
        (9, 26),
        (17, 28),
        (31, 28),
        (42, 26),
        (47, 23),
        (19, 30),
        (26, 29),
        (36, 27),
        (0, 16),
        (3, 15),
        (45, 10),
        (38, 30),
    ]
    .into_iter()
    .enumerate()
    {
        let v = (phase * 1.35 + i as f32 * 3.8).sin();
        let c = if y > 20 {
            0xffce88e8
        } else if x > 10 && x < 35 {
            0xffff9850
        } else {
            0xffff829f
        };
        d.fill(
            rect(3. + x as f32 * sx, top + y as f32 * sy + 2.2 * v, 4.8, 4.8),
            0.3,
            alpha(c, 0.59 + v * 0.24),
        );
    }
}
