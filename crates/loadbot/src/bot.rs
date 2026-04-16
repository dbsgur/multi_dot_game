//! 봇 하나의 접속부터 종료까지.

mod peers;
mod steps;

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, encode_client, hit_kind};
use rand::rngs::SmallRng;
use rand::{RngExt, SeedableRng};
use tokio::sync::watch;
use tokio::time::{
    Instant, Interval, MissedTickBehavior, interval, interval_at, sleep_until, timeout,
};

use crate::api::{Api, describe};
use crate::behavior::{Behavior, Brain, Scene};
use crate::check::{Finding, Findings, Own, View, Violation};
use crate::map::{Map, Place, Pos};
use crate::roster::{PeerVitals, Roster, Sightings};
use crate::rules::{Aim, Grown, Prize, Rules, Skill, WEAPON_KINDS, first_town, in_town};
use crate::stats::Stats;
use crate::transport::{Conn, Inbound, WtEndpoints};

use steps::Pending;

const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// 때리거나 거래할 때가 됐는지 살피는 간격.
const ACT_EVERY: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(5);
/// 화면을 다른 봇들의 실제 자리와 견주는 간격.
const AUDIT_EVERY: Duration = Duration::from_secs(5);
const MAX_UNACKED: usize = 3;
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
/// 안전지대에서 바쁘게 지내는 봇이 1분에 하는 말. 가끔 채팅 제한에도 걸린다.
const TOWN_CHAT_RATE: f64 = 20.0;
/// 겉모습을 바꿔 보는 간격(초). 다른 요청의 답을 기다리느라 못 했으면 곧 다시 살핀다.
const LOOK_EVERY: Range<f64> = 10.0..30.0;
const LOOK_RETRY: Duration = Duration::from_millis(300);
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
    pub place: Place,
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
    let ended = bot.play_until(&mut stop, &mut conn).await;
    shared.stats.connected.fetch_sub(1, Relaxed);
    shared.roster.remove(id);
    if let Err(e) = ended {
        shared.stats.disconnected(describe(&e));
    }
    conn.close().await;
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
    own: Own<'a>,
    found: Findings,
    brain: Brain,
    /// 30레벨이 되면 환생하는지. 높은 레벨로 남아 사냥하는 봇도 있어야 한다.
    reborns: bool,
    rng: SmallRng,
    welcomed: bool,
    /// 부활을 기다리기 시작한 때. 너무 늦어 위반으로 알렸으면 다시 `None`이다.
    died_at: Option<Instant>,
    /// 죽은 뒤 걸음과 이동이 정말 되지 않는지 아직 확인하지 않았는지.
    unproven: bool,
    unanswered: bool,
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
    /// 걷지 않고 옮겨져 줄 서 있던 걸음이 버려졌다. 그 거절은 서버 탓이 아니다.
    leapt: bool,
    /// 이 프레임에 내가 쓴 이동 스킬의 떠난 자리와 가려던 칸 수. 옮겨진 자리와 맞춰 본다.
    strode: Option<(Pos, u8)>,
    /// 대상 없이 바라보는 쪽으로 쓰겠다고 보낸, 적에게 쓰는 스킬.
    aired: Option<u8>,
    /// 방금 보낸 요청에 이어, 답을 기다리지 않고 바꿔 달라고 할 겉모습.
    relook: Option<u32>,
    ping: Option<Ping>,
    started: Instant,
}

impl<'a> Bot<'a> {
    fn new(shared: &'a Shared, id: usize, lossy: bool) -> Self {
        let mut rng = SmallRng::seed_from_u64(id as u64);
        let now = Instant::now();
        let reborns = id.is_multiple_of(2);
        let mind = SmallRng::seed_from_u64(rng.random());
        let look = shared.rules.looks.any(&mut rng);
        Self {
            id,
            shared,
            view: View::new(&shared.rules, lossy),
            own: Own::new(&shared.rules).made_with(look),
            found: Findings::default(),
            brain: Brain::new(shared.behavior, shared.place, reborns, mind),
            reborns,
            rng,
            welcomed: false,
            died_at: None,
            unproven: false,
            unanswered: false,
            was_dead: false,
            at: (0, 0),
            confirmed: (0, 0),
            listed_at: now,
            shown: None,
            pending: VecDeque::with_capacity(MAX_UNACKED),
            next_seq: 1,
            resync: false,
            leapt: false,
            strode: None,
            aired: None,
            relook: None,
            ping: None,
            started: now,
        }
    }

    async fn join(&mut self, use_wt: bool) -> Result<Conn> {
        let api = &self.shared.api;
        let token = api
            .guest(
                &nickname(self.shared.name_tag, self.id),
                (self.id % usize::from(WEAPON_KINDS)) as u8 + 1,
                self.own.look(),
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

    /// 끊기거나 끄라는 신호가 올 때까지 한다. 끄는 동안에는 봇들이 차례로 사라져 화면이 실제와
    /// 다르므로, 신호를 먼저 보고 그 뒤로는 견주지 않는다.
    async fn play_until(
        &mut self,
        stop: &mut watch::Receiver<bool>,
        conn: &mut Conn,
    ) -> Result<()> {
        tokio::select! {
            biased;
            _ = stop.changed() => Ok(()),
            ended = self.play(conn) => ended,
        }
    }

    /// 끊길 때까지 돈다. 항상 끊긴 이유를 오류로 돌려준다.
    async fn play(&mut self, conn: &mut Conn) -> Result<()> {
        let mut steps = self.steps();
        let mut acts = interval(ACT_EVERY);
        acts.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pings = interval(PING_EVERY);
        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut audits = interval_at(Instant::now() + AUDIT_EVERY, AUDIT_EVERY);
        audits.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut chat_at = self.next_chat();
        let mut look_at = Instant::now() + self.until_look();
        let is_busy = !matches!(self.shared.behavior, Behavior::Walk | Behavior::Crowd);

        loop {
            let msg = tokio::select! {
                inbound = conn.recv() => {
                    self.receive(inbound?)?;
                    None
                }
                _ = steps.tick() => self.next_step(),
                _ = acts.tick(), if is_busy => self.next_act(),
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
                () = sleep_until(look_at) => {
                    let look = self.next_look();
                    let wait = if look.is_some() { self.until_look() } else { LOOK_RETRY };
                    look_at = Instant::now() + wait;
                    look
                }
            };
            let mut next = msg;
            while let Some(msg) = next {
                conn.send(encode_client(&msg)).await?;
                next = self.next_again();
            }
            if steps.period() != self.pace() {
                steps = self.steps();
            }
        }
    }

    /// 한 칸 걷는 시간. 이동 은혜를 고르면 짧아진다.
    fn pace(&self) -> Duration {
        Duration::from_millis(self.own.step_ms().into())
    }

    fn steps(&self) -> Interval {
        let pace = self.pace();
        let mut steps = interval_at(Instant::now() + pace, pace);
        steps.set_missed_tick_behavior(MissedTickBehavior::Delay);
        steps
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
        self.was_dead = self.own.is_dead();
        if datagram {
            self.view
                .datagram(payload.len(), tick, &msgs, &mut self.found);
        } else {
            // 싸우며 무기를 바꿔 드는 것은 거래로 세지 않는다.
            let dealing = self
                .own
                .gear()
                .deal()
                .is_some_and(|deal| !matches!(deal.msg, ClientMsg::Swap { .. }));
            let (travelled, looked) = (self.own.travelled(), self.own.looked());
            let dressed = self.own.dressed();
            self.own.frame(tick, &msgs, &self.view, &mut self.found);
            self.view.reliable(tick, &msgs, &mut self.found);
            // 버려진 걸음의 거절은 옮겨졌다는 소식보다 먼저 온다.
            self.leapt |= msgs.iter().any(|msg| match msg {
                ServerMsg::Teleport { id, .. } => self.view.is_self(*id),
                _ => false,
            });
            if self.own.travelled() != travelled {
                self.count(&self.shared.stats.trips[self.id], 1);
            }
            if self.own.looked() != looked {
                self.count(&self.shared.stats.looks[self.id], 1);
            }
            if self.own.dressed() != dressed {
                self.count(&self.shared.stats.dresses, 1);
            }
            self.show_vitals(tick);
            let refused = msgs
                .iter()
                .any(|msg| matches!(msg, ServerMsg::Reject { .. }));
            if dealing && self.own.gear().deal().is_none() && !refused && !self.own.is_dead() {
                self.count(&self.shared.stats.deals[self.id], 1);
            }
        }
        self.was_dead |= self.own.is_dead();
        self.report_found();

        let kills = self.view.publish(tick, &self.shared.sightings);
        self.count(&self.shared.stats.hunting.kills, kills);
        self.strode = None;
        for msg in msgs {
            self.handle(msg)?;
        }
        Ok(())
    }

    fn report_found(&mut self) {
        for finding in self.found.drain() {
            self.shared.stats.violation(self.id, finding);
        }
    }

    fn handle(&mut self, msg: ServerMsg) -> Result<()> {
        let stats = &self.shared.stats;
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
                self.leapt = !self.pending.is_empty();
                // 이동 스킬은 걸을 수 없는 칸 앞에서만 일찍 멈추고, 그 너머로 건너뛰지 않는다.
                if let Some((from, far)) = self.strode.take()
                    && !self.shared.map.stops_at(from, (x, y), far)
                {
                    let wrong =
                        format!("{from:?}에서 {far}칸을 가는 이동 스킬로 {:?}에 섬", (x, y));
                    self.violation(Violation::BadLeap, wrong);
                }
                // 뛰어든 것이 아니면 멀리 있던 사람들 사이에 갑자기 나타난다.
                if self.was_dead || in_town((x, y)) {
                    self.died_at = None;
                    self.appear((x, y));
                } else {
                    self.stand((x, y));
                }
                self.move_to((x, y));
            }
            ServerMsg::Death { id } if self.view.is_self(id) => {
                self.died_at = Some(Instant::now());
                (self.unproven, self.unanswered) = (true, true);
                self.count(&stats.hunting.deaths, 1);
            }
            ServerMsg::Hit { src, dst, kind, .. }
                if self.view.is_self(dst) && src != dst && kind != hit_kind::HEAL =>
            {
                self.brain.hurt_by(src);
            }
            ServerMsg::Reward { exp, gold, help } => {
                self.count(&stats.rewards[self.id], 1);
                self.count(&stats.hunting.exp, exp.into());
                // 보상과 함께 오른 레벨은 이미 적혀 있으므로 그 앞의 레벨로도 본다.
                let level = self.own.stats().map_or(1, |me| me.level);
                let rebirths = self.own.boons().total();
                let is_boss = |level| {
                    let me = Grown { level, rebirths };
                    self.shared.rules.prize(me, exp, gold, help) == Some(Prize::Boss)
                };
                if is_boss(level) || is_boss(level.saturating_sub(1).max(1)) {
                    self.count(&stats.boss.rewards, 1);
                }
            }
            ServerMsg::SkillFx { src, skill, x, y } if self.view.is_self(src) => {
                let skill = self.shared.rules.skill(skill);
                let ultimate = skill.is_some_and(|skill| skill.is_ultimate());
                self.count(&stats.hunting.ultimates, ultimate.into());
                let moving = skill.filter(|skill| skill.moves());
                self.count(&stats.hunting.strides, moving.is_some().into());
                let aired = skill.is_some_and(|skill| self.aired.take() == Some(skill.id));
                self.count(&stats.hunting.aired, aired.into());
                self.strode = moving.map(|skill| ((x, y), skill.size));
            }
            ServerMsg::Reborn { id, .. } if self.view.is_self(id) => {
                stats.rebirths[self.id].fetch_add(1, Relaxed);
                self.brain.reborn();
            }
            ServerMsg::BossPoints { points, .. } => {
                stats.boss.points[self.id].fetch_max(points, Relaxed);
            }
            ServerMsg::Cooldown { skill, ms } => {
                self.brain.accepted(skill, Duration::from_millis(ms.into()));
            }
            ServerMsg::Pong { t } => match self.ping.take_if(|ping| ping.t == t) {
                Some(ping) if stats.is_measuring() => stats.ping.record(ping.sent.elapsed()),
                Some(_) => {}
                None => self.violation(Violation::UnexpectedPong, format!("t {t}")),
            },
            ServerMsg::Reject { code } => {
                if stats.is_measuring() {
                    stats.rejected(code);
                }
                self.brain.rejected(code);
            }
            ServerMsg::Kick { reason, text } => bail!("Kick {reason} {text}"),
            _ => {}
        }
        Ok(())
    }

    /// 판단하는 쪽과 그 근거.
    fn mind(&mut self) -> (&mut Brain, Scene<'_>) {
        let scene = Scene {
            rules: &self.shared.rules,
            map: &self.shared.map,
            view: &self.view,
            own: &self.own,
            at: self.at,
            confirmed: self.confirmed,
        };
        (&mut self.brain, scene)
    }

    fn next_act(&mut self) -> Option<ClientMsg> {
        let act = if self.own.is_dead() {
            // 죽을 때마다 한 번, 마을로 보내 달라고 하고 겉모습도 바꿔 달라고 해 본다.
            // 서버가 답하면 위반이다.
            let zone = first_town().id;
            let probe =
                std::mem::take(&mut self.unanswered).then_some(ClientMsg::Travel { zone })?;
            self.relook = self
                .shared
                .rules
                .looks
                .another(self.own.look(), &mut self.rng);
            probe
        } else {
            let (brain, scene) = self.mind();
            brain.next_act(scene)?
        };
        self.sending(&act);
        Some(act)
    }

    /// 방금 보낸 요청에 답을 기다리지 않고 이어 보낼 것.
    fn next_again(&mut self) -> Option<ClientMsg> {
        let relook = self.relook.take().map(|look| ClientMsg::Look { look });
        let act = relook.or_else(|| self.brain.again())?;
        self.sending(&act);
        Some(act)
    }

    /// 겉모습을 바꿔 달라고 한다. 대개는 다른 것으로, 가끔은 고를 수 없는 것이나 지금 것으로,
    /// 또 가끔은 바꾸자마자 한 번 더 청해 거절당한다. 답이 섞이지 않게 다른 요청의 답을
    /// 기다리지 않을 때만 한다.
    fn next_look(&mut self) -> Option<ClientMsg> {
        let (brain, scene) = self.mind();
        if scene.own.is_dead() || !brain.can_deal(scene) {
            return None;
        }
        let (looks, now) = (&self.shared.rules.looks, self.own.look());
        let look = match self.rng.random_range(0..8) {
            0 => looks.unknown(&mut self.rng),
            1 => now,
            again => {
                let look = looks.another(now, &mut self.rng)?;
                if again < 4 {
                    self.relook = looks.another(look, &mut self.rng);
                }
                look
            }
        };
        let act = ClientMsg::Look { look };
        self.sending(&act);
        Some(act)
    }

    fn until_look(&mut self) -> Duration {
        Duration::from_secs_f64(self.rng.random_range(LOOK_EVERY))
    }

    /// 보내기 직전에 세고, 답이 오면 맞춰 볼 수 있게 적어 둔다.
    fn sending(&mut self, act: &ClientMsg) {
        if let &ClientMsg::Skill { skill, target: 0 } = act {
            let hostile = |skill: &Skill| skill.aim == Aim::Enemy;
            self.aired = Some(skill).filter(|&id| self.shared.rules.skill(id).is_some_and(hostile));
        }
        let stats = &self.shared.stats;
        let counter = match act {
            ClientMsg::Attack { .. } => &stats.hunting.attacks,
            ClientMsg::Skill { .. } => &stats.hunting.skills,
            ClientMsg::Swap { .. } => &stats.trading.swaps,
            ClientMsg::UsePotion { .. } => &stats.trading.potions,
            ClientMsg::Enhance { .. } => &stats.trading.enhances,
            ClientMsg::Equip { .. } | ClientMsg::Unequip { .. } => &stats.trading.fittings,
            ClientMsg::Block { .. } => &stats.trading.blocks,
            ClientMsg::Rebirth { .. } => &stats.trading.rebirths,
            ClientMsg::Travel { .. } => &stats.trading.travels,
            ClientMsg::Look { .. } => &stats.trading.looks,
            _ => &stats.trading.sales,
        };
        self.count(counter, 1);
        self.own.asked(act);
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
        let rate = match self.shared.behavior {
            Behavior::Town | Behavior::Travel => self.shared.chat_rate.max(TOWN_CHAT_RATE),
            _ => self.shared.chat_rate,
        };
        if rate <= 0.0 {
            return None;
        }
        // 모든 봇이 같은 순간에 말하지 않게 간격을 흩는다.
        let wait = 60.0 / rate * self.rng.random_range(0.5..1.5);
        Some(Instant::now() + Duration::from_secs_f64(wait))
    }

    fn violation(&self, kind: Violation, detail: String) {
        self.shared
            .stats
            .violation(self.id, Finding { kind, detail });
    }

    /// 재는 동안에만 센다.
    fn count(&self, counter: &AtomicU64, more: u64) {
        if self.shared.stats.is_measuring() {
            counter.fetch_add(more, Relaxed);
        }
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
mod tests;
