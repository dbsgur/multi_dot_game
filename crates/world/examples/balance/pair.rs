//! 둘이 함께: 각자의 시간당 경험치를 혼자일 때와 비교한다.

use protocol::ServerMsg;
use world::{CharacterSave, TICKS_PER_SEC};

use crate::common::rules::Kind;
use crate::party::{Party, Stage};
use crate::solo::home_of;
use crate::usual;

/// 한 번에 사냥하는 시간(분).
const MINUTES: u32 = 30;

/// `team`이 `kind`를 사냥할 때 각자의 시간당 경험치와, 모두가 죽은 횟수.
pub fn hunt(stage: &Stage, team: &[u8], level: u8, kind: &Kind, seed: u64) -> (Vec<f64>, u32) {
    let saves = team.iter().enumerate().map(|(i, &weapon)| CharacterSave {
        name: format!("동료{i}"),
        pos: Some(home_of(stage, kind)),
        ..usual(&stage.rules, weapon, level)
    });
    let mut party = Party::new(stage, saves.collect(), seed, None);
    let mut earned = vec![0; team.len()];
    let mut deaths = 0;
    while party.now < MINUTES * 60 * TICKS_PER_SEC {
        party.keep_level(level);
        party.hunt(kind, 0.55);
        party.tick(|i, bot, msg| match *msg {
            ServerMsg::Reward { exp, .. } => earned[i] += exp,
            ServerMsg::Death { id } if id == bot.me.id => deaths += 1,
            _ => {}
        });
    }
    let per_hour = |exp: u32| f64::from(exp * 60 / MINUTES);
    (earned.into_iter().map(per_hour).collect(), deaths)
}

/// `level`에 어울리는 사냥감들.
pub fn preys(stage: &Stage, level: u8) -> impl Iterator<Item = &Kind> {
    let all = stage.rules.monsters.iter();
    all.filter(move |kind| kind.level + 8 >= level && kind.level <= level + 5)
}
