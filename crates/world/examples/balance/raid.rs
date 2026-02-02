//! 보스와 싸운다.

use protocol::ServerMsg;
use world::{CharacterSave, Pos, TICKS_PER_SEC};

use crate::party::{Party, Stage};
use crate::usual;

/// 보스가 나올 때까지 기다리는 틱 수.
const APPEARS: u32 = 50;
/// 바닥 표시를 보고 움직이기까지의 틱 수.
const REACTION: u32 = 4;
/// 보스는 제단에서 이만큼 안에 있는 사람만 노린다.
const AIM: u8 = 14;

pub struct Outcome {
    /// 못 잡으면 `None`.
    pub seconds: Option<f64>,
    pub deaths: u32,
}

/// 모두 `level`인 `team`이 제단 둘레에서 기다렸다가 싸운다.
pub fn raid(stage: &Stage, team: &[u8], level: u8, seed: u64) -> Outcome {
    let altar = Pos::new(stage.rules.altar.x, stage.rules.altar.y);
    let saves = team.iter().zip(0u8..).map(|(&weapon, i)| {
        let near = Pos::new(altar.x - 8 + i % 4 * 4, altar.y - 8 + i / 4 * 4);
        CharacterSave {
            name: format!("동료{i}"),
            pos: Some(stage.land.nearest_open(near)),
            ..usual(&stage.rules, weapon, level)
        }
    });
    let mut party = Party::new(stage, saves.collect(), seed, Some(APPEARS));
    let (mut deaths, mut appeared, mut fallen, mut boss) = (0, None, false, None);
    loop {
        party.raid(altar);
        party.tick(|_, bot, msg| match *msg {
            ServerMsg::Death { id } if id == bot.me.id => deaths += 1,
            ServerMsg::Death { id } if boss == Some(id) => fallen = true,
            _ => {}
        });
        let alive = party.bots[0].me.boss.is_some();
        boss = boss.or(party.bots[0].me.boss);
        if alive && appeared.is_none() {
            appeared = Some(party.now);
        }
        let since = appeared.map(|at| party.now - at);
        if fallen || (since.is_some() && !alive) {
            let seconds = f64::from(since.unwrap_or(0)) / f64::from(TICKS_PER_SEC);
            return Outcome {
                seconds: fallen.then_some(seconds),
                deaths,
            };
        }
    }
}

impl Party<'_> {
    /// 살아 있는 사람은 모두 보스와 싸우고, 쓰러졌던 사람은 제단으로 달려온다.
    fn raid(&mut self, altar: Pos) {
        let friends = self.friends();
        for bot in &mut self.bots {
            if bot.me.dead {
                continue;
            }
            let now = bot.now;
            let slam = bot.me.slam.filter(|slam| slam.lands_at >= now);
            let seen = slam.filter(|slam| now >= slam.told_at + REACTION);
            let hits = |pos: Pos| seen.is_some_and(|s| pos.distance(s.at) <= s.radius);

            // 많이 다치면 물러났다가 돌아온다.
            bot.hiding = match bot.hiding {
                true => bot.hp_ratio() < 0.7,
                false => bot.hp_ratio() < 0.35 && bot.pain > 0.0,
            };
            let boss = bot.me.boss.filter(|id| bot.me.monsters.contains_key(id));
            // 오가는 길에 덤비는 몬스터는 잡고 간다.
            let stray = bot.me.nearest(|_, m| bot.is_aggressive(m.kind));
            let away = boss.is_none() || bot.me.at.distance(altar) > AIM;
            let stray = stray.filter(|&(_, distance)| away && distance <= 1);
            match stray.map(|(id, _)| id).or(boss) {
                Some(foe) => bot.attack(foe, &friends),
                None => bot.drink(0.7, 0.3),
            }
            if !bot.can_step() || stray.is_some() {
                continue;
            }
            let here = bot.me.at;
            let goal = boss.map(|id| (bot.me.monsters[&id].at, bot.weapon.range));
            let (at, reach) = goal.unwrap_or((altar, 5));
            if hits(here) {
                bot.path = bot.land.path(here, |pos| !hits(pos));
                bot.walk();
            } else if bot.hiding {
                let others = bot.me.monsters.values();
                let strays: Vec<Pos> = others
                    .filter(|m| bot.is_aggressive(m.kind))
                    .map(|m| m.at)
                    .collect();
                let safe = |pos: Pos| strays.iter().all(|at| at.distance(pos) > 7);
                let hidden = |pos: Pos| pos.distance(altar) > AIM && safe(pos);
                bot.path = bot.land.path(here, hidden);
                bot.walk();
            } else if here.distance(at) > reach {
                bot.path = bot.land.path(here, |pos| pos.distance(at) <= reach);
                // 곧 내려칠 자리로는 들어가지 않는다.
                let next = bot.path.front().and_then(|&dir| bot.land.step(here, dir));
                if next.is_some_and(|next| !hits(next)) {
                    bot.walk();
                }
            }
        }
    }
}
