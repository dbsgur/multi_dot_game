use protocol::{ServerMsg, slot};

use crate::bag::Bag;
use crate::data::item::ItemKind;
use crate::data::{GameData, floor};
use crate::events::Audience;
use crate::growth::MAX_LEVEL;
use crate::player::WEAPON_KINDS;
use crate::rng::Rng;
use crate::world::World;
use crate::zone::Zone;

/// 희귀한 등급. 장신구만 있다.
const RARE: u8 = 2;
/// 일반과 고급이 갑옷이 아니라 무기일 확률.
const WEAPON_CHANCE: f64 = 0.6;
/// 무기가 지금 낀 종류일 확률.
const OWN_KIND_CHANCE: f64 = 0.7;
/// 장비의 단계가 바뀌는 레벨 간격.
const LEVELS_PER_TIER: u8 = 10;
/// 바깥 땅의 장비가 나오는 가장 낮은 보상 레벨. 그 장비를 끼는 레벨이다.
const OUTER_LEVEL: u8 = 21;

/// 보상 레벨에 맞는 장비 단계: 1~10이면 1, 11~20이면 2, 21~30이면 3.
pub(crate) fn tier_of(level: u8) -> u8 {
    (level.clamp(1, MAX_LEVEL) - 1) / LEVELS_PER_TIER + 1
}

/// 희귀, 고급, 일반 순서로 보아 하나만 고른다. `roll`은 0 이상 1 미만이고, 확률마다 `share`를 곱한다.
pub(crate) fn pick_grade(chances: [f64; 3], share: f64, roll: f64) -> Option<u8> {
    let mut edge = 0.0;
    (0..=RARE).rev().find(|&grade| {
        edge += chances[usize::from(grade)] * share;
        roll < edge
    })
}

/// 드롭에서 자주 나오는 종류: 손과 예비 칸에 낀 무기. 같은 종류 둘은 하나로 센다.
fn own_kinds(bag: &Bag) -> Vec<u8> {
    let data = GameData::load();
    let hands = [slot::MAIN, slot::SPARE].into_iter();
    let held = hands.filter_map(|hand| data.weapon_of(bag.in_slot(hand)?.item));
    let mut kinds: Vec<u8> = held.map(|weapon| weapon.id).collect();
    kinds.dedup();
    kinds
}

fn pick_kind(own: &[u8], rng: &mut Rng) -> ItemKind {
    if !rng.hits(WEAPON_CHANCE) {
        return ItemKind::Armor;
    }
    let likely = rng.hits(OWN_KIND_CHANCE);
    let kinds = (1..=WEAPON_KINDS).filter(|kind| own.contains(kind) == likely);
    let kinds: Vec<u8> = kinds.collect();
    ItemKind::Weapon(kinds[rng.below(kinds.len())])
}

impl World {
    /// `zone`의 몬스터에게서 장비가 나왔는지 뽑는다. `level`은 보상 레벨, `share`는 몫(0~1).
    pub(crate) fn roll_drop(&mut self, slot: u16, zone: Zone, level: u8, share: f64) -> Option<u8> {
        let grade = pick_grade(self.data.drop_chance, share, self.rng.unit())?;
        // 바깥 땅의 장비는 낄 레벨에 거의 닿았고, 권하는 횟수의 절반은 환생한 사람에게만 나온다.
        let rebirths = u32::from(self.player(slot).boons.rebirths());
        let outer = zone
            .outer()
            .filter(|land| level >= OUTER_LEVEL && 2 * rebirths >= u32::from(land.rebirths));
        let tier = outer.map_or(tier_of(level), |land| land.tier);
        Some(self.pick_item(slot, tier, grade))
    }

    /// `slot`에게 줄 `tier`단계, `grade`(0 일반, 1 고급, 2 희귀)의 장비를 고른다.
    pub(crate) fn pick_item(&mut self, slot: u16, tier: u8, grade: u8) -> u8 {
        let own = own_kinds(&self.player(slot).bag);
        let kind = match grade {
            RARE => ItemKind::Accessory,
            _ => pick_kind(&own, &mut self.rng),
        };
        let wanted = (kind, tier, grade);
        let items = self.data.items().iter();
        let items = items.filter(|item| (item.kind, item.tier, item.grade) == wanted);
        let ids: Vec<u8> = items.map(|item| item.id).collect();
        ids[self.rng.below(ids.len())]
    }

    /// 새 장비를 준다. 가방이 가득 차 있으면 하나를 팔아 자리를 만든다.
    pub(crate) fn give_item(&mut self, slot: u16, item: u8) {
        if self.player(slot).bag.is_full() && !self.make_room(slot, item) {
            return;
        }
        let uid = self.player_mut(slot).bag.add(item);
        self.events
            .push(Audience::Only(slot), ServerMsg::Loot { uid, item });
    }

    /// 가방 속 장비와 `new` 가운데 가장 싼 하나를 판매가의 절반에 판다. 강화한 것은 팔지 않고,
    /// 값이 같으면 `new`를 판다. `new`가 팔려 더 넣을 것이 없으면 `false`.
    fn make_room(&mut self, slot: u16, new: u8) -> bool {
        let data = self.data;
        let price = |item: u8| data.item(item).map_or(0, |gear| gear.sell_price);
        let player = self.player_mut(slot);
        let plain = player.bag.loose().filter(|stack| stack.plus == 0);
        let cheapest = plain.min_by_key(|stack| price(stack.item)).cloned();
        let old = cheapest.filter(|stack| price(stack.item) < price(new));
        if let Some(stack) = &old {
            player.bag.remove(stack.uid);
        }
        let item = old.as_ref().map_or(new, |stack| stack.item);
        let gold = floor(f64::from(price(item)) * data.auto_sell_ratio);
        player.earn(gold);
        let msg = ServerMsg::AutoSold {
            item,
            plus: 0,
            gold,
        };
        self.events.push(Audience::Only(slot), msg);
        old.is_some()
    }
}

#[cfg(test)]
mod tests;
