//! 봇 하나의 접속부터 종료까지.

use std::collections::VecDeque;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, dir, encode_client, hit_kind, reject};
use rand::rngs::SmallRng;
use rand::{RngExt, SeedableRng};
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval, interval_at, sleep_until, timeout};

use crate::api::{Api, describe};
use crate::behavior::{Behavior, Brain, Scene};
use crate::check::{Finding, View, Violation, Vitals};
use crate::map::{Map, Pos, step};
use crate::roster::{PeerVitals, Roster, Sightings};
use crate::rules::Rules;
use crate::stats::Stats;
use crate::transport::{Conn, Inbound, WtEndpoints};

const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
const STEP_EVERY: Duration = Duration::from_millis(300);
/// 공격할 때가 됐는지 살피는 간격.
const BLOW_EVERY: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(5);
/// 화면을 다른 봇들의 실제 자리와 견주는 간격.
const AUDIT_EVERY: Duration = Duration::from_secs(5);
/// 갑자기 나타난 뒤 모두의 화면에 보일 때까지 넉넉히 기다리는 시간.
const LISTED_AFTER: Duration = Duration::from_secs(5);
const MAX_UNACKED: usize = 3;
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
const NAME_CHARS: &[u8; 29] = b"0123456789bcdfghjkmnpqrstvwxz";
const CHAT_LINES: [&str; 4] = [
    "안녕하세요",
    "같이 사냥해요",
    "여기 어디예요?",
    "잠깐 쉴게요",
];

pub struct Shared {
    pub api: Api,
    pub map: Map,
    pub rules: Rules,
    pub stats: Stats,
    pub roster: Roster,
    pub sightings: Sightings,
    pub behavior: Behavior,
    /// 분당 채팅 수.
    pub chat_rate: f64,
    /// 실행할 때마다 달라 이전 실행의 닉네임과 겹치지 않게 한다.
    pub name_tag: u32,
    pub wt: Option<WtEndpoints>,
}

pub async fn run(shared: &Shared, id: usize, use_wt: bool, mut stop: watch::Receiver<bool>) {
    let mut bot = Bot::new(shared, id, use_wt);
    let joined = tokio::select! {
        joined = timeout(JOIN_TIMEOUT, bot.join(use_wt)) => joined,
        _ = stop.changed() => return,
    };
    let mut conn = match joined {
        Ok(Ok(conn)) => conn,
        Ok(Err(e)) => return shared.stats.join_failed(describe(&e)),
        Err(_) => return shared.stats.join_failed("시간 초과".into()),
    };

    shared.stats.joined.fetch_add(1, Relaxed);
    shared.stats.connected.fetch_add(1, Relaxed);
    let ended = tokio::select! {
        ended = bot.play(&mut conn) => ended,
        _ = stop.changed() => Ok(()),
    };
    shared.stats.connected.fetch_sub(1, Relaxed);
    shared.roster.remove(id);
    if let Err(e) = ended {
        shared.stats.disconnected(describe(&e));
    }
    conn.close().await;
}

struct Pending {
    seq: u16,
    sent: Instant,
    to: Pos,
    overdue: bool,
}

struct Ping {
    t: u32,
    sent: Instant,
    overdue: bool,
}

struct Bot<'a> {
    id: usize,
    shared: &'a Shared,
    view: View<'a>,
    vitals: Vitals<'a>,
    found: Vec<Finding>,
    brain: Brain,
    rng: SmallRng,
    welcomed: bool,
    /// 부활을 기다리기 시작한 때. 너무 늦어 위반으로 알렸으면 다시 `None`이다.
    died_at: Option<Instant>,
    /// 죽은 뒤 걸음이 정말 거절되는지 아직 확인하지 않았는지.
    unproven: bool,
    /// 지금 처리하는 프레임의 앞이나 뒤에 죽어 있었는지.
    was_dead: bool,
    /// 아직 답을 못 받은 이동까지 반영한 자리.
    at: Pos,
    /// 서버가 마지막으로 알려 준 내 자리.
    confirmed: Pos,
    /// 이때부터 모두에게 보여야 한다.
    listed_at: Instant,
    /// 다른 봇들의 화면과 견줄 내 상태.
    shown: Option<PeerVitals>,
    pending: VecDeque<Pending>,
    next_seq: u16,
    /// 거절당한 뒤 이미 보낸 이동의 답이 모두 올 때까지 새로 보내지 않는다.
    resync: bool,
    ping: Option<Ping>,
    started: Instant,
}

impl<'a> Bot<'a> {
    fn new(shared: &'a Shared, id: usize, lossy: bool) -> Self {
        let mut rng = SmallRng::seed_from_u64(id as u64);
        let now = Instant::now();
        Self {
            id,
            shared,
            view: View::new(&shared.rules, lossy),
            vitals: Vitals::new(&shared.rules),
            found: Vec::new(),
            brain: Brain::new(shared.behavior, SmallRng::seed_from_u64(rng.random())),
            rng,
            welcomed: false,
            died_at: None,
            unproven: false,
            was_dead: false,
            at: (0, 0),
            confirmed: (0, 0),
            listed_at: now,
            shown: None,
            pending: VecDeque::with_capacity(MAX_UNACKED),
            next_seq: 1,
            resync: false,
            ping: None,
            started: now,
        }
    }

    async fn join(&mut self, use_wt: bool) -> Result<Conn> {
        let api = &self.shared.api;
        let token = api
            .guest(
                &nickname(self.shared.name_tag, self.id),
                (self.id / 2 % 2) as u8,
            )
            .await
            .context("게스트 생성 실패")?;
        let mut conn = match &self.shared.wt {
            Some(endpoints) if use_wt => Conn::webtransport(endpoints, self.id)
                .await
                .context("WebTransport 접속 실패")?,
            _ => Conn::websocket(&api.ws_url())
                .await
                .context("WebSocket 접속 실패")?,
        };
        let hello = ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            token,
        };
        conn.send(encode_client(&hello)).await?;
        while !self.welcomed {
            let inbound = conn.recv().await.context("Welcome을 받기 전에 끊김")?;
            self.receive(inbound)?;
        }
        Ok(conn)
    }

    /// 끊길 때까지 돈다. 항상 끊긴 이유를 오류로 돌려준다.
    async fn play(&mut self, conn: &mut Conn) -> Result<()> {
        let mut steps = interval(STEP_EVERY);
        steps.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut blows = interval(BLOW_EVERY);
        blows.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pings = interval(PING_EVERY);
        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut audits = interval_at(Instant::now() + AUDIT_EVERY, AUDIT_EVERY);
        audits.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut chat_at = self.next_chat();
        let hunting = self.shared.behavior == Behavior::Hunt;

        loop {
            let msg = tokio::select! {
                inbound = conn.recv() => {
                    self.receive(inbound?)?;
                    None
                }
                _ = steps.tick() => self.next_step(),
                _ = blows.tick(), if hunting => self.next_blow(),
                _ = pings.tick() => self.next_ping(),
                _ = audits.tick() => {
                    self.audit();
                    None
                }
                () = async {
                    match chat_at {
                        Some(at) => sleep_until(at).await,
                        None => std::future::pending().await,
                    }
                } => {
                    chat_at = self.next_chat();
                    let line = CHAT_LINES[self.rng.random_range(0..CHAT_LINES.len())];
                    Some(ClientMsg::Chat { text: line.into() })
                }
            };
            if let Some(msg) = msg {
                conn.send(encode_client(&msg)).await?;
            }
        }
    }

    fn receive(&mut self, inbound: Inbound) -> Result<()> {
        let Inbound { payload, datagram } = inbound;
        let traffic = &self.shared.stats.traffic[self.id];
        let counter = if datagram {
            &traffic.datagram
        } else {
            &traffic.reliable
        };
        counter.fetch_add(payload.len() as u64, Relaxed);

        let (tick, msgs) = match protocol::decode_frame(&payload) {
            Ok(frame) => frame,
            Err(e) => {
                self.violation(Violation::Decode, format!("{e}, {}바이트", payload.len()));
                return Ok(());
            }
        };
        self.was_dead = self.vitals.is_dead();
        if datagram {
            self.view
                .datagram(payload.len(), tick, &msgs, &mut self.found);
        } else {
            self.view.reliable(tick, &msgs, &mut self.found);
            self.vitals.frame(tick, &msgs, &mut self.found);
            self.show_vitals(tick);
        }
        self.was_dead |= self.vitals.is_dead();
        self.report_found();

        let stats = &self.shared.stats;
        let kills = self.view.publish(tick, &self.shared.sightings);
        if stats.is_measuring() {
            stats.hunting.kills.fetch_add(kills, Relaxed);
        }
        for msg in msgs {
            self.handle(msg)?;
        }
        Ok(())
    }

    fn report_found(&mut self) {
        for finding in self.found.drain(..) {
            self.shared.stats.violation(self.id, finding);
        }
    }

    fn audit(&mut self) {
        self.stand(self.confirmed);
        let others = self.shared.roster.others(self.id);
        self.view.audit(
            self.confirmed,
            others,
            &self.shared.sightings,
            &mut self.found,
        );
        self.report_found();
    }

    /// 서버가 알려 준 내 자리를 다른 봇들이 볼 수 있게 적어 둔다.
    fn stand(&mut self, at: Pos) {
        self.confirmed = at;
        if Instant::now() >= self.listed_at
            && let Some(id) = self.view.self_id()
        {
            self.shared.roster.set(self.id, id, at);
        }
    }

    /// 걷지 않고 나타난 자리. 남들의 화면에 나타날 때까지 견주지 않는다.
    fn appear(&mut self, at: Pos) {
        self.shared.roster.remove(self.id);
        self.listed_at = Instant::now() + LISTED_AFTER;
        self.stand(at);
    }

    /// 내 레벨과 체력도 다른 봇들이 볼 수 있게 적어 둔다.
    fn show_vitals(&mut self, tick: u32) {
        let Some(me) = self.vitals.stats() else {
            return;
        };
        let mut now = PeerVitals {
            level: me.level,
            hp_pct: me.hp_pct(),
            dead: self.vitals.is_dead(),
            since: tick,
        };
        if let Some(before) = self.shown
            && (before.level, before.hp_pct, before.dead) == (now.level, now.hp_pct, now.dead)
        {
            now.since = before.since;
        }
        self.shown = Some(now);
        self.shared.roster.set_vitals(self.id, now);
        self.shared.stats.levels[self.id].store(me.level, Relaxed);
    }

    fn handle(&mut self, msg: ServerMsg) -> Result<()> {
        match msg {
            ServerMsg::Welcome {
                version,
                map_hash,
                x,
                y,
                ..
            } => {
                if version != PROTOCOL_VERSION || map_hash != self.shared.map.hash {
                    bail!("서버의 프로토콜({version})이나 맵({map_hash:#010x})이 다르다");
                }
                self.at = (x, y);
                self.appear((x, y));
                self.welcomed = true;
            }
            ServerMsg::StepAck { seq, x, y, ok } => self.on_ack(seq, (x, y), ok),
            ServerMsg::Teleport { id, x, y } if self.view.is_self(id) => {
                self.died_at = None;
                self.appear((x, y));
                self.move_to((x, y));
            }
            ServerMsg::Death { id } if self.view.is_self(id) => {
                self.died_at = Some(Instant::now());
                self.unproven = true;
                if self.shared.stats.is_measuring() {
                    self.shared.stats.hunting.deaths.fetch_add(1, Relaxed);
                }
            }
            ServerMsg::Hit { src, dst, kind, .. }
                if self.view.is_self(dst) && kind != hit_kind::HEAL =>
            {
                if let Brain::Hunt(hunter) = &mut self.brain {
                    hunter.hurt_by(src);
                }
            }
            ServerMsg::Reward { exp, .. } if self.shared.stats.is_measuring() => {
                let stats = &self.shared.stats;
                stats.rewards[self.id].fetch_add(1, Relaxed);
                stats.hunting.exp.fetch_add(u64::from(exp), Relaxed);
            }
            ServerMsg::Cooldown { slot, ms } => {
                if let Brain::Hunt(hunter) = &mut self.brain {
                    hunter.skill_accepted(slot, Duration::from_millis(u64::from(ms)));
                }
            }
            ServerMsg::Pong { t } => match self.ping.take_if(|ping| ping.t == t) {
                Some(ping) if self.shared.stats.is_measuring() => {
                    self.shared.stats.ping.record(ping.sent.elapsed());
                }
                Some(_) => {}
                None => self.violation(Violation::UnexpectedPong, format!("t {t}")),
            },
            ServerMsg::Reject { code } => self.on_reject(code),
            ServerMsg::Kick { reason, text } => bail!("Kick {reason} {text}"),
            _ => {}
        }
        Ok(())
    }

    fn on_reject(&mut self, code: u8) {
        if self.shared.stats.is_measuring() {
            self.shared.stats.rejected(code);
        }
        // 화면이 조금 늦거나 죽고 부활하는 사이에 보낸 요청은 거절될 수 있다.
        let may_happen = matches!(
            code,
            reject::OUT_OF_RANGE
                | reject::NOT_ENOUGH_MP
                | reject::COOLDOWN
                | reject::NOT_IN_TOWN
                | reject::NOT_FOUND
                | reject::CHAT_LIMIT
        );
        if !may_happen {
            self.violation(Violation::UnexpectedReject, format!("코드 {code}"));
        }
        if let Brain::Hunt(hunter) = &mut self.brain {
            hunter.rejected(code);
        }
    }

    fn on_ack(&mut self, seq: u16, at: Pos, ok: bool) {
        self.stand(at);
        let Some(step) = self.pending.pop_front_if(|s| s.seq == seq) else {
            let expected = self.pending.front().map(|s| s.seq);
            self.violation(
                Violation::UnexpectedAck,
                format!("{seq}, 기다리던 것 {expected:?}"),
            );
            return;
        };
        let stats = &self.shared.stats;
        if stats.is_measuring() {
            stats.ack.record(step.sent.elapsed());
            // 죽은 것을 알기 전에 보낸 걸음이 거절되는 것은 맞다.
            stats
                .step_rejected
                .fetch_add(u64::from(!ok && !self.was_dead), Relaxed);
        }
        if ok && !self.resync && at != step.to {
            self.violation(
                Violation::AckPosition,
                format!("seq {seq}, 예측 {:?}, 서버 {at:?}", step.to),
            );
            self.resync = true;
        }
        if !ok || self.resync {
            self.move_to(at);
        }
    }

    fn move_to(&mut self, at: Pos) {
        self.at = at;
        self.resync = true;
        self.brain.forget_path();
    }

    fn check_overdue(&mut self) {
        if let Some(oldest) = self.pending.front_mut()
            && !oldest.overdue
            && oldest.sent.elapsed() > ANSWER_TIMEOUT
        {
            oldest.overdue = true;
            let detail = format!("seq {}", oldest.seq);
            self.violation(Violation::AckTimeout, detail);
        }
        if let Some(ping) = &mut self.ping
            && !ping.overdue
            && ping.sent.elapsed() > ANSWER_TIMEOUT
        {
            ping.overdue = true;
            let detail = format!("t {}", ping.t);
            self.violation(Violation::PongTimeout, detail);
        }
        if self
            .died_at
            .take_if(|died| died.elapsed() > ANSWER_TIMEOUT)
            .is_some()
        {
            self.violation(Violation::ReviveTimeout, format!("{:?}", self.at));
        }
    }

    /// 판단하는 쪽과 그 근거.
    fn mind(&mut self) -> (&mut Brain, Scene<'_>) {
        let scene = Scene {
            rules: &self.shared.rules,
            map: &self.shared.map,
            view: &self.view,
            vitals: &self.vitals,
            at: self.at,
            confirmed: self.confirmed,
        };
        (&mut self.brain, scene)
    }

    fn next_step(&mut self) -> Option<ClientMsg> {
        self.check_overdue();
        if self.pending.len() >= MAX_UNACKED || (self.resync && !self.pending.is_empty()) {
            return None;
        }
        if self.vitals.is_dead() {
            return self.step_while_dead();
        }
        self.resync = false;
        let (brain, scene) = self.mind();
        let dir = brain.next_dir(scene)?;
        self.at = step(self.at, dir)?;
        if self.shared.stats.is_measuring() {
            self.shared.stats.steps.fetch_add(1, Relaxed);
        }
        Some(self.send_step(dir))
    }

    /// 죽을 때마다 한 번, 갈 수 있는 쪽으로 걸어 본다. 서버가 받아 주면 위반이다.
    fn step_while_dead(&mut self) -> Option<ClientMsg> {
        if !std::mem::take(&mut self.unproven) {
            return None;
        }
        let is_open =
            |&dir: &u8| step(self.confirmed, dir).is_some_and(|to| self.shared.map.is_walkable(to));
        let dir = (dir::DOWN..=dir::RIGHT).find(is_open)?;
        Some(self.send_step(dir))
    }

    fn send_step(&mut self, dir: u8) -> ClientMsg {
        let seq = self.next_seq;
        self.next_seq = seq.wrapping_add(1);
        self.pending.push_back(Pending {
            seq,
            sent: Instant::now(),
            to: self.at,
            overdue: false,
        });
        ClientMsg::Step { seq, dir }
    }

    fn next_blow(&mut self) -> Option<ClientMsg> {
        if self.vitals.is_dead() {
            return None;
        }
        let (brain, scene) = self.mind();
        let blow = brain.next_blow(scene)?;
        let hunting = &self.shared.stats.hunting;
        if self.shared.stats.is_measuring() {
            match blow {
                ClientMsg::Skill { .. } => &hunting.skills,
                _ => &hunting.attacks,
            }
            .fetch_add(1, Relaxed);
        }
        Some(blow)
    }

    fn next_ping(&mut self) -> Option<ClientMsg> {
        if self.ping.is_some() {
            return None;
        }
        let t = self.started.elapsed().as_millis() as u32;
        self.ping = Some(Ping {
            t,
            sent: Instant::now(),
            overdue: false,
        });
        Some(ClientMsg::Ping { t })
    }

    fn next_chat(&mut self) -> Option<Instant> {
        if self.shared.chat_rate <= 0.0 {
            return None;
        }
        // 모든 봇이 같은 순간에 말하지 않게 간격을 흩는다.
        let wait = 60.0 / self.shared.chat_rate * self.rng.random_range(0.5..1.5);
        Some(Instant::now() + Duration::from_secs_f64(wait))
    }

    fn violation(&self, kind: Violation, detail: String) {
        self.shared
            .stats
            .violation(self.id, Finding::new(kind, detail));
    }
}

/// `봇` + 실행 번호 4자 + 봇 번호 3자. 규칙이 허용하는 최대 길이인 8자다.
fn nickname(tag: u32, id: usize) -> String {
    let digits = |mut n: usize, len: usize| {
        let mut out = String::with_capacity(len);
        for _ in 0..len {
            out.push(char::from(NAME_CHARS[n % NAME_CHARS.len()]));
            n /= NAME_CHARS.len();
        }
        out
    };
    format!("봇{}{}", digits(tag as usize, 4), digits(id, 3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    use crate::map::tests::split_map;

    fn shared() -> Shared {
        Shared {
            api: Api::new("http://127.0.0.1:1", None).unwrap(),
            map: split_map(),
            rules: Rules::load().unwrap(),
            stats: Stats::new(1),
            roster: Roster::new(1),
            sightings: Sightings::new(),
            behavior: Behavior::Walk,
            chat_rate: 0.0,
            name_tag: 0,
            wt: None,
        }
    }

    fn walking(shared: &Shared) -> Bot<'_> {
        let mut bot = Bot::new(shared, 0, false);
        bot.at = (50, 50);
        bot
    }

    fn sent_seq(msg: Option<ClientMsg>) -> Option<u16> {
        match msg {
            Some(ClientMsg::Step { seq, .. }) => Some(seq),
            _ => None,
        }
    }

    #[test]
    fn nicknames_are_unique_and_valid() {
        let names: HashSet<_> = (0..5_000).map(|id| nickname(123_456, id)).collect();
        assert_eq!(names.len(), 5_000);
        assert!(names.iter().all(|n| n.chars().count() == 8));
        assert_ne!(nickname(1, 0), nickname(2, 0));
    }

    #[test]
    fn at_most_three_steps_wait_for_an_answer() {
        let shared = shared();
        let mut bot = walking(&shared);
        let sent: Vec<_> = (0..5).map(|_| sent_seq(bot.next_step())).collect();
        assert_eq!(sent, [Some(1), Some(2), Some(3), None, None]);
        let first = bot.pending[0].to;
        bot.on_ack(1, first, true);
        assert_eq!(sent_seq(bot.next_step()), Some(4));
        assert_eq!(shared.stats.violations(), []);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_that_never_comes_is_counted_once() {
        let shared = shared();
        let mut bot = walking(&shared);
        bot.next_step();
        assert!(bot.next_ping().is_some());
        for _ in 0..30 {
            tokio::time::advance(Duration::from_millis(300)).await;
            bot.next_step();
        }
        assert_eq!(bot.next_ping(), None);
        assert_eq!(
            shared.stats.violations(),
            [(Violation::AckTimeout, 1), (Violation::PongTimeout, 1)]
        );
    }

    #[test]
    fn a_rejection_moves_back_and_waits_for_steps_already_sent() {
        let shared = shared();
        let mut bot = walking(&shared);
        for _ in 0..3 {
            bot.next_step();
        }
        bot.on_ack(1, (50, 50), false);
        bot.on_ack(2, (50, 50), false);
        assert_eq!(bot.next_step(), None);
        // 거절을 보내는 사이 도착한 이동은 서버가 새 자리에서 받아들인다.
        bot.on_ack(3, (51, 50), true);
        assert_eq!(bot.at, (51, 50));
        assert_eq!(sent_seq(bot.next_step()), Some(4));
        assert_eq!(shared.stats.violations(), []);
    }

    #[test]
    fn wrong_answers_are_violations() {
        let shared = shared();
        let mut bot = walking(&shared);
        bot.next_step();
        bot.on_ack(9, (50, 50), true);
        bot.on_ack(1, (200, 200), true);
        assert_eq!(bot.at, (200, 200));
        assert_eq!(
            shared.stats.violations(),
            [(Violation::UnexpectedAck, 1), (Violation::AckPosition, 1)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn death_excuses_refused_steps_but_not_a_missing_revival() {
        let shared = shared();
        shared.stats.measuring.store(true, Relaxed);
        let mut bot = walking(&shared);
        let frame = |msgs: &[ServerMsg]| {
            let mut payload = protocol::begin_frame(1);
            msgs.iter()
                .for_each(|msg| protocol::Wire::put(msg, &mut payload));
            Inbound {
                payload: payload.into(),
                datagram: false,
            }
        };
        let refused = |seq| ServerMsg::StepAck {
            seq,
            x: 50,
            y: 50,
            ok: false,
        };
        let welcome = ServerMsg::Welcome {
            version: PROTOCOL_VERSION,
            self_id: 0,
            map_hash: shared.map.hash,
            x: 50,
            y: 50,
            dir: 0,
            job: 0,
            guest: true,
            admin: false,
            name: "봇".into(),
        };
        bot.receive(frame(&[welcome])).unwrap();
        bot.next_step();
        bot.next_step();
        bot.receive(frame(&[refused(1), ServerMsg::Death { id: 0 }]))
            .unwrap();
        bot.receive(frame(&[refused(2)])).unwrap();
        assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);
        assert_eq!(shared.stats.hunting.deaths.load(Relaxed), 1);

        let revive_timeouts = || {
            let found = shared.stats.violations();
            found.iter().any(|v| v.0 == Violation::ReviveTimeout)
        };
        // 한 번은 걸어 보고, 거절당하면 부활할 때까지 가만히 있는다.
        assert_eq!(sent_seq(bot.next_step()), Some(3));
        assert_eq!(bot.next_step(), None);
        bot.receive(frame(&[refused(3)])).unwrap();
        assert_eq!(shared.stats.step_rejected.load(Relaxed), 0);
        tokio::time::advance(Duration::from_secs(4)).await;
        assert_eq!(bot.next_step(), None);
        assert!(!revive_timeouts());
        tokio::time::advance(Duration::from_secs(2)).await;
        assert_eq!(bot.next_step(), None);
        assert!(revive_timeouts());
    }

    #[test]
    fn some_rejections_can_never_be_right() {
        let shared = shared();
        let mut bot = walking(&shared);
        bot.on_reject(reject::OUT_OF_RANGE);
        assert_eq!(shared.stats.violations(), []);
        bot.on_reject(reject::SKILL_LOCKED);
        assert_eq!(
            shared.stats.violations(),
            [(Violation::UnexpectedReject, 1)]
        );
    }
}
