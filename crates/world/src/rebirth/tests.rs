use protocol::ItemStack;

use super::*;
use crate::map::Pos;
use crate::player::CharacterSave;
use crate::world::testing::{KATANA, Sim, refusals};

mod gear;
mod lives;
mod numbers;
mod request;

const GLAIVE: u8 = 1;
const BOW: u8 = 7;
const ORB: u8 = 8;
const BEADS: u8 = 9;

/// 장비마다 (장비 번호, 강화, 칸). uid는 1부터 차례로 붙는다.
fn stacks(items: &[(u8, u8, u8)]) -> Vec<ItemStack> {
    let stacks = items
        .iter()
        .zip(1..)
        .map(|(&(item, plus, slot), uid)| ItemStack {
            uid,
            item,
            plus: plus.into(),
            slot,
        });
    stacks.collect()
}

/// 마을에 서 있는 30레벨.
fn elder(items: &[(u8, u8, u8)], boons: Boons) -> CharacterSave {
    CharacterSave {
        level: 30,
        pos: Some(Pos::new(128, 128)),
        items: stacks(items),
        next_uid: 100,
        boons,
        ..CharacterSave::new_guest("가".into(), KATANA)
    }
}

/// `weapon`의 은혜만 고른 사람.
fn chosen(weapon: u8, cooldowns: u8, powers: u16) -> Boons {
    let mut boons = Boons::default();
    boons.cooldowns[index_of(weapon)] = cooldowns;
    boons.powers[index_of(weapon)] = powers;
    boons
}

fn slots(slots: u8) -> Boons {
    Boons {
        slots,
        ..Boons::default()
    }
}
