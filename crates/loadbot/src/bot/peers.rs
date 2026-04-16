//! 내 상태를 다른 봇들에게 알리고, 그들의 상태와 내 화면을 견준다.

use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use tokio::time::Instant;

use super::Bot;
use crate::map::Pos;
use crate::roster::{PeerDress, PeerLook, PeerVitals};
use crate::rules::MAX_LEVEL;

/// 갑자기 나타난 뒤 모두의 화면에 보일 때까지 넉넉히 기다리는 시간.
const LISTED_AFTER: Duration = Duration::from_secs(5);

impl Bot<'_> {
    pub(super) fn audit(&mut self) {
        self.stand(self.confirmed);
        let others = self.shared.roster.others(self.id);
        let compared = self.view.audit(
            (self.confirmed, self.own.step_ms()),
            others,
            &self.shared.sightings,
            &mut self.found,
        );
        let audits = &self.shared.stats.audits;
        self.count(&audits.times, 1);
        self.count(&audits.people, compared.people);
        self.count(&audits.places, compared.places);
        self.count(&audits.monsters, compared.monsters);
        self.report_found();
    }

    /// 서버가 알려 준 내 자리를 다른 봇들이 볼 수 있게 적어 둔다.
    pub(super) fn stand(&mut self, at: Pos) {
        self.confirmed = at;
        if Instant::now() >= self.listed_at
            && let Some(id) = self.view.self_id()
        {
            self.shared.roster.set(self.id, id, at, self.own.step_ms());
        }
    }

    /// 걷지 않고 나타난 자리. 남들의 화면에 나타날 때까지 견주지 않는다.
    pub(super) fn appear(&mut self, at: Pos) {
        self.shared.roster.remove(self.id);
        self.listed_at = Instant::now() + LISTED_AFTER;
        self.stand(at);
    }

    /// 내 레벨과 환생, 체력, 겉모습, 낀 장비도 다른 봇들이 볼 수 있게 적어 둔다.
    pub(super) fn show_vitals(&mut self, tick: u32) {
        let Some(me) = self.own.stats() else {
            return;
        };
        let look = PeerLook {
            look: self.own.look(),
            since: self.own.looked().unwrap_or(0),
        };
        self.shared.roster.set_look(self.id, look);
        let dress = PeerDress {
            worn: self.own.dress(),
            since: self.own.dressed().unwrap_or(0),
        };
        self.shared.roster.set_dress(self.id, dress);
        let mut now = PeerVitals {
            level: me.level,
            rebirths: self.own.boons().total(),
            speed: self.own.boons().speed,
            hp_pct: me.hp_pct(),
            weapon: self.own.hand(),
            dead: self.own.is_dead(),
            since: tick,
        };
        if let Some(before) = self.shown
            && (PeerVitals {
                since: tick,
                ..before
            }) == now
        {
            now.since = before.since;
        }
        self.shown = Some(now);
        self.shared.roster.set_vitals(self.id, now);
        let stats = &self.shared.stats;
        stats.levels[self.id].store(me.level, Relaxed);
        if self.reborns && me.level == MAX_LEVEL {
            stats.veterans[self.id].store(true, Relaxed);
        }
    }
}
