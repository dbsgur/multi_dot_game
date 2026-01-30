use protocol::ClientMsg::UsePotion;

use super::*;
use crate::world::testing::{Sim, hits, refusals};

/// 물약 둘씩을 가진, 거의 빈 10레벨.
fn thirsty() -> (Sim, u16) {
    let mut sim = Sim::new();
    let id = sim.join_as("가", 6, 10, 90, 90);
    sim.advance();
    let player = sim.player(id);
    (player.hp, player.mp) = (1, 1);
    (player.hp_potion, player.mp_potion) = (2, 2);
    player.regen.hp_from = u32::MAX;
    sim.advance();
    (sim, id)
}

fn cooldowns(msgs: &[ServerMsg]) -> Vec<(u8, u32)> {
    let cooldown = |msg: &ServerMsg| match *msg {
        ServerMsg::Cooldown { skill, ms } => Some((skill, ms)),
        _ => None,
    };
    msgs.iter().filter_map(cooldown).collect()
}

#[test]
fn a_potion_fills_forty_percent_of_the_maximum() {
    let (mut sim, id) = thirsty();
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    let msgs = sim.ask(id, UsePotion { kind: 0 });
    let player = sim.player(id);
    let max = player.stats.max_hp;
    assert_eq!(player.hp, 1 + max * 2 / 5);
    assert_eq!((player.hp_potion, player.mp_potion), (1, 2));
    assert_eq!(cooldowns(&msgs), [(254, 8000)]);
    let (hp, pct) = (player.hp, player.hp_pct());
    let heal = (id, id, hp - 1, protocol::hit_kind::HEAL, pct);
    assert_eq!(hits(&msgs), [heal]);
    assert_eq!(hits(sim.last(watcher)), [heal], "남들에게도 보인다");

    let mp = sim.player(id).mp;
    let msgs = sim.ask(id, UsePotion { kind: 1 });
    let player = sim.player(id);
    assert_eq!(player.mp, mp + player.stats.max_mp * 2 / 5);
    assert_eq!(player.mp_potion, 1);
    assert_eq!(cooldowns(&msgs), [(255, 8000)]);
}

#[test]
fn a_potion_never_overfills() {
    let (mut sim, id) = thirsty();
    let max = sim.player(id).stats.max_hp;
    sim.player(id).hp = max - 1;
    sim.ask(id, UsePotion { kind: 0 });
    assert_eq!(sim.player(id).hp, max);
}

#[test]
fn a_potion_is_kept_when_it_would_be_wasted() {
    let (mut sim, id) = thirsty();
    let player = sim.player(id);
    (player.hp, player.mp) = (player.stats.max_hp, player.stats.max_mp);
    for kind in [0, 1] {
        let refused = refusals(&sim.ask(id, UsePotion { kind }));
        assert_eq!(refused, [reject::ALREADY_FULL]);
    }
    let player = sim.player(id);
    assert_eq!((player.hp_potion, player.mp_potion), (2, 2));
    (player.hp, player.hp_potion) = (1, 0);
    let refused = refusals(&sim.ask(id, UsePotion { kind: 0 }));
    assert_eq!(refused, [reject::NO_POTION]);
    let refused = refusals(&sim.ask(id, UsePotion { kind: 2 }));
    assert_eq!(refused, [reject::NOT_FOUND]);
}

#[test]
fn each_kind_waits_eight_seconds_of_its_own_even_after_reconnecting() {
    let (mut sim, id) = thirsty();
    sim.ask(id, UsePotion { kind: 0 });
    assert!(refusals(&sim.ask(id, UsePotion { kind: 1 })).is_empty());
    let refused = refusals(&sim.ask(id, UsePotion { kind: 0 }));
    assert_eq!(refused, [reject::COOLDOWN]);
    assert_eq!(sim.player(id).hp_potion, 1);

    let mut save = sim.leave(id);
    assert_eq!((save.hp_potion, save.mp_potion), (1, 1));
    save.hp = 1;
    let id = sim.join(save);
    let msgs = sim.ask(id, UsePotion { kind: 0 });
    assert_eq!(cooldowns(&msgs), [(254, 7700), (255, 7800)]);
    assert_eq!(refusals(&msgs), [reject::COOLDOWN]);
    let mut waited = 4;
    while sim.player(id).hp_potion == 1 {
        sim.player(id).hp = 1;
        sim.ask(id, UsePotion { kind: 0 });
        waited += 1;
    }
    assert_eq!(waited, 81, "쓴 틱에서 정확히 80틱 뒤");
}
