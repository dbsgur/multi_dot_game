//! 좌표만으로 정해지는 무작위 값. 어느 컴퓨터에서나 같은 맵이 나오게 정수 해시와 사칙연산만 쓴다.

/// 0 이상 1 미만. 이웃한 칸끼리 관계가 없다.
pub fn chance(seed: u32, x: i32, y: i32) -> f32 {
    let mut hash = seed.wrapping_mul(0x9e37_79b9)
        ^ (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (y as u32).wrapping_mul(0x1656_67b1);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    ((hash ^ (hash >> 16)) >> 8) as f32 / (1u32 << 24) as f32
}

/// -1~1. 덩어리의 크기가 `period`칸쯤 되게 부드럽게 바뀐다.
pub fn patches(seed: u32, x: i32, y: i32, period: f32) -> f32 {
    (smooth(seed, x, y, period) * 2.0 + smooth(seed + 1, x, y, period / 2.0)) / 3.0
}

fn smooth(seed: u32, x: i32, y: i32, period: f32) -> f32 {
    // 덩어리의 모서리가 맵의 가로세로와 나란하지 않게 격자를 돌려 놓는다.
    let (x, y) = (x as f32, y as f32);
    let (fx, fy) = ((x * 0.8 + y * 0.6) / period, (y * 0.8 - x * 0.6) / period);
    let (left, top) = (fx.floor(), fy.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(fx - left), ease(fy - top));
    let corner = |dx, dy| chance(seed, left as i32 + dx, top as i32 + dy);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let above = mix(corner(0, 0), corner(1, 0), tx);
    let below = mix(corner(0, 1), corner(1, 1), tx);
    mix(above, below, ty) * 2.0 - 1.0
}
