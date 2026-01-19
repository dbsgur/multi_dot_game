use crate::canvas::SIZE;

/// 칸마다 가장 가까운 곡선까지의 거리. `REACH`칸보다 멀면 무한대.
pub struct Distance(Vec<f32>);

const REACH: i32 = 9;
const STEPS: i32 = 64;

impl Distance {
    /// 점들을 차례로 지나는 매끄러운 곡선(Catmull-Rom)들까지의 거리.
    pub fn to_curves(curves: &[&[(i32, i32)]]) -> Self {
        let mut distance = Self(vec![f32::INFINITY; (SIZE * SIZE) as usize]);
        for curve in curves {
            // 1부터 센다. 양 끝 너머는 끝점을 한 번 더 쓴다.
            let point = |i: usize| {
                let (x, y) = curve[i.clamp(1, curve.len()) - 1];
                (x as f32, y as f32)
            };
            for i in 1..curve.len() {
                let ends = [point(i - 1), point(i), point(i + 1), point(i + 2)];
                for step in 0..=STEPS {
                    let t = step as f32 / STEPS as f32;
                    distance.mark(spline(ends.map(|p| p.0), t), spline(ends.map(|p| p.1), t));
                }
            }
        }
        distance
    }

    pub fn at(&self, x: i32, y: i32) -> f32 {
        self.0[(y * SIZE + x) as usize]
    }

    fn mark(&mut self, px: f32, py: f32) {
        let around = |center: f32| {
            let center = center as i32;
            (center - REACH).max(0)..=(center + REACH).min(SIZE - 1)
        };
        for y in around(py) {
            for x in around(px) {
                let (dx, dy) = (x as f32 - px, y as f32 - py);
                let nearest = &mut self.0[(y * SIZE + x) as usize];
                *nearest = nearest.min((dx * dx + dy * dy).sqrt());
            }
        }
    }
}

fn spline([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let slope = (c - a) * t;
    let bend = (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t;
    let twist = (3.0 * b - a - 3.0 * c + d) * t * t * t;
    b + 0.5 * (slope + bend + twist)
}
