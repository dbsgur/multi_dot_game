//! 보스에게만 있는 규칙: 체력을 알리는 방법, 남은 시간, 맵 전체에 알리는 소식, 내려치기.

use protocol::{ServerMsg, boss_state, hit_kind};

use super::fight::Fight;
use super::view::View;
use super::{Findings, Violation};
use crate::map::Pos;
use crate::rules::{TICK_MS, distance, ticks};

const TICKS_PER_SEC: u32 = 1000 / TICK_MS;
/// 떠나기까지 이만큼(초) 남으면 맵 전체에 알린다.
const LAST_CALL: u16 = 60;

/// 지금까지 들은 보스.
#[derive(Default)]
pub struct Lair {
    /// 마지막 `Boss`의 상태와 남은 초.
    told: Option<(u8, u16)>,
    id: u16,
    /// 떠날 tick이 있을 범위.
    leaves: Option<(u32, u32)>,
    /// 누군가 보스를 때리는 것을 마지막으로 본 tick.
    struck: Option<u32>,
    slam: Option<Slam>,
    /// 접속한 tick. 그 앞의 내려치기 표시는 모른다.
    joined: u32,
}

/// 보스가 바닥에 표시한 내려치기.
#[derive(Clone, Copy)]
struct Slam {
    at: Pos,
    radius: u8,
    lands_at: u32,
}

/// 프레임 하나에서 보스에 대해 들은 것.
#[derive(Default)]
pub struct BossTurn {
    /// 누가 때린 `Hit`에서 체력 비율이 달라졌다.
    moved: bool,
    /// 달라진 체력을 보스가 보이는 모두에게 알리는 `Hit`이 왔다. 그 틱의 마지막 `Hit`이다.
    pub shown: bool,
    /// 맵 전체에 알린 소식과, 그렇게 알려야 하는 일의 수.
    pub news: u32,
    events: u32,
}

impl View<'_> {
    pub(super) fn is_boss(&self, id: u16) -> bool {
        self.monster(id)
            .is_some_and(|(kind, _)| self.rules.is_boss(kind))
    }

    /// 보스인데 보이지 않는지. 보스의 번호는 `Boss`로 안다.
    pub(super) fn is_hidden_boss(&self, id: u16) -> bool {
        let alive = matches!(self.boss.told, Some((boss_state::ALIVE, _)));
        alive && self.boss.id == id && !self.sees(id)
    }

    /// 곧 내려칠 자리와 반지름.
    pub fn slam(&self) -> Option<(Pos, u8)> {
        let slam = self.boss.slam?;
        (self.tick <= slam.lands_at).then_some((slam.at, slam.radius))
    }

    /// `at`에 있는 사람이 `tick`에 내려치기를 맞는지. 접속하기 전에 표시한 것은 모르므로 맞는다고 본다.
    pub(super) fn is_slammed(&self, tick: u32, at: Pos) -> bool {
        let unknown = tick < self.boss.joined + self.rules.boss.slam_warning_ticks;
        let marked = |slam: Slam| slam.lands_at == tick && distance(slam.at, at) <= slam.radius;
        unknown || self.boss.slam.is_some_and(marked)
    }

    /// 보스가 체력과 점수를 처음으로 되돌렸을 수 있는지. 누가 싸운 지 얼마 되지 않았으면 그럴 수 없다.
    pub(super) fn may_start_over(&self, tick: u32) -> bool {
        let struck = self.boss.struck;
        struck.is_none_or(|at| tick >= at + self.rules.boss.reset_ticks)
    }

    pub(super) fn join(&mut self, tick: u32) {
        self.boss.joined = tick;
    }

    /// 보이는 보스의 체력을 바꾸거나 알린 `Hit`. 보이지 않는 사람이 때린 것은 오지 않고,
    /// 달라진 체력만 보스가 보스에게 준 `Hit` 하나로 모아서 온다.
    pub(super) fn boss_hit(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit {
            src,
            dst,
            amount,
            kind,
            hp_pct,
        } = msg
        else {
            return;
        };
        let Some(before) = self.seen.get(&dst).map(|seen| seen.hp_pct) else {
            return;
        };
        let turn = &mut fight.boss;
        let heals = kind == hit_kind::HEAL;
        let tells = src == dst;
        let ok = tells == heals && (!tells || amount == 0);
        turn.shown |= tells;
        turn.moved |= !tells && hp_pct != before;
        // 사람이 들고 나면 비율을 지켜 반올림하므로 1%는 오를 수 있다.
        let starts_over = tells && hp_pct == 100 && self.may_start_over(tick);
        let fits = hp_pct <= before.saturating_add(1) || starts_over;
        out.check(ok && fits, Violation::BadBoss, || {
            format!("tick {tick}, 보스 체력 {before}% 다음에 {msg:?}")
        });
        if kind == hit_kind::NORMAL {
            self.boss.struck = Some(tick);
        }
    }

    /// 모두에게 1초마다 오는 보스의 상태가 앞서 들은 것, 화면의 보스와 맞는지 본다.
    pub(super) fn boss_state(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let &ServerMsg::Boss {
            state, next_in, id, ..
        } = msg
        else {
            return;
        };
        let alive = state == boss_state::ALIVE;
        let before = self.boss.told.replace((state, next_in));
        let event = |(was, left)| was != state || alive && left > LAST_CALL && next_in <= LAST_CALL;
        fight.boss.events += u32::from(before.is_some_and(event));

        let was = std::mem::replace(&mut self.boss.id, id);
        if !alive {
            // 죽으면 `Death`, 떠나면 `Leave`가 먼저 온다.
            let left = self.gone.get(&was) == Some(&tick);
            let due = self.boss.leaves.take();
            let in_time = due.is_none_or(|(first, last)| (first..=last).contains(&tick));
            out.check(!left || in_time, Violation::BadBoss, || {
                format!("tick {tick}, {due:?}에 떠난다던 보스가 떠남")
            });
            self.boss.struck = None;
            return;
        }
        self.check_time_left(tick, id == was, next_in, fight.joining, out);
        self.check_boss(tick, msg, out);
    }

    /// 떠날 때까지 남은 시간은 처음에 정해진 대로 줄어들기만 한다.
    fn check_time_left(
        &mut self,
        tick: u32,
        same: bool,
        next_in: u16,
        joining: bool,
        out: &mut Findings,
    ) {
        let left = u32::from(next_in) * TICKS_PER_SEC;
        // 초를 올림해서 온다. 접속하며 받은 것은 한 틱 앞에 센 것이다.
        let first = (tick + left + u32::from(!joining)).saturating_sub(TICKS_PER_SEC);
        let last = tick + left;
        let known = self.boss.leaves.filter(|_| same);
        let (earliest, latest) = known.unwrap_or((first, last));
        let agreed = (first.max(earliest), last.min(latest));
        let ok = agreed.0 <= agreed.1
            && (TICKS_PER_SEC..=self.rules.boss.lifetime_ticks).contains(&left);
        out.check(ok, Violation::BadBoss, || {
            format!("tick {tick}, {next_in}초 뒤 떠남, 앞서 들은 것은 tick {known:?}")
        });
        self.boss.leaves = Some(if ok { agreed } else { (first, last) });
    }

    fn check_boss(&self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Boss {
            id,
            x,
            y,
            hp,
            max_hp,
            ..
        } = msg
        else {
            return;
        };
        let rules = &self.rules.boss;
        let mut ok = (1..=max_hp).contains(&hp)
            && rules.hp_fits(max_hp, u16::MAX.into())
            && distance((x, y), rules.altar()) <= rules.roam_radius;
        if let Some(seen) = self.seen.get(&id) {
            let percent = (u64::from(hp) * 100 / u64::from(max_hp.max(1))).max(1);
            ok &= !seen.body.is_player()
                && u64::from(seen.hp_pct) == percent
                // 이번 틱의 걸음은 뒤에 온다.
                && (self.lossy || distance(seen.at, (x, y)) <= 1);
        }
        out.check(ok, Violation::BadBoss, || {
            let shown = self.seen.get(&id).map(|seen| (seen.at, seen.hp_pct));
            format!("tick {tick}, 화면의 (자리, 체력%) {shown:?}, {msg:?}")
        });
    }

    /// 보스 둘레나, 제단 근처에서 물러나 있는 한 사람의 자리를 내려친다.
    pub(super) fn mark_slam(&mut self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Slam { x, y, radius, ms } = msg else {
            return;
        };
        let rules = &self.rules.boss;
        let off = distance((x, y), rules.altar());
        let ok = u32::from(ms) == rules.slam_warning_ticks * TICK_MS
            && (radius == rules.slam_radius && off <= rules.roam_radius
                || radius == rules.far_slam_radius && off <= rules.arena_radius);
        out.check(ok, Violation::BadBoss, || format!("tick {tick}, {msg:?}"));
        self.boss.slam = Some(Slam {
            at: (x, y),
            radius,
            lands_at: tick + ticks(ms.into()),
        });
    }

    /// 프레임이 끝난 뒤, 와야 했는데 오지 않은 것을 찾는다.
    pub(super) fn settle_boss(&self, tick: u32, fight: &Fight, out: &mut Findings) {
        let turn = &fight.boss;
        out.check(
            !turn.moved || turn.shown || self.boss().is_none(),
            Violation::BadBoss,
            || format!("tick {tick}, 보스의 체력이 달라졌는데 모두에게 알리지 않음"),
        );
        out.check(
            turn.news == turn.events || fight.joining,
            Violation::BadBoss,
            || {
                format!(
                    "tick {tick}, 알릴 일 {}번에 보스 소식 {}번, {:?}",
                    turn.events, turn.news, self.boss.told
                )
            },
        );
    }
}

#[cfg(test)]
mod tests;
