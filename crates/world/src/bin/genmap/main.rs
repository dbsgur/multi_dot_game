//! 맵을 만든다. `cargo run -p world --release --bin genmap [쓸 곳]`

mod canvas;
mod center;
mod curve;
mod data;
mod east;
mod finish;
mod frame;
mod hell;
mod land;
mod layout;
mod noise;
mod picture;
mod places;
mod sky;
mod space;
mod west;
mod wild;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use world::fnv1a;

use data::{ZONES, is_walkable, zone_at};
use frame::World;

fn main() -> std::io::Result<()> {
    let file = std::env::args().nth(1).map(PathBuf::from);
    let file = file.unwrap_or_else(data::map_file);
    let world = frame::paint();
    report(&world);
    let bytes = world.map.into_tiles();
    std::fs::write(&file, &bytes)?;
    println!(
        "{}: {} bytes, hash {:08x}",
        file.display(),
        bytes.len(),
        fnv1a(&bytes)
    );
    Ok(())
}

/// 구역마다 걸을 수 있는 칸. 띠를 뺀 비율이 싸울 자리가 얼마나 트였는지를 보여 준다.
fn report(world: &World) {
    #[derive(Default, Clone)]
    struct Count {
        all: usize,
        rim: usize,
        open: usize,
        filled: usize,
    }
    let mut counts = vec![Count::default(); ZONES.zones.len()];
    let zone = |x, y| zone_at(x, y).unwrap_or_else(|| panic!("({x}, {y}) belongs to no zone"));
    for ((x, y), rim) in world.map.area().cells().zip(&world.rim) {
        let count = &mut counts[zone(x, y)];
        count.all += 1;
        count.rim += usize::from(*rim);
        count.open += usize::from(is_walkable(world.map.tile(x, y)));
    }
    for &(x, y) in &world.filled {
        counts[zone(x, y)].filled += 1;
    }
    println!("걸을 수 있음 / 띠를 뺀 칸 (비율), 전체에서의 비율, 메운 칸");
    for (
        Count {
            all,
            rim,
            open,
            filled,
        },
        zone,
    ) in counts.into_iter().zip(&ZONES.zones)
    {
        let inside = all - rim;
        let percent = |of: usize| 100.0 * open as f64 / of as f64;
        println!(
            "{open:>7} / {inside:>7} ({:4.1}%) {:4.1}% {filled:>5}  {}",
            percent(inside),
            percent(all),
            zone.name
        );
    }
}
