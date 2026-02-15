//! 봇 하나의 접속부터 종료까지.

mod steps;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, encode_client, hit_kind};
use rand::rngs::SmallRng;
use rand::{RngExt, SeedableRng};
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval, interval_at, sleep_until, timeout};

use crate::api::{Api, describe};
use crate::behavior::{Behavior, Brain, Scene};
use crate::check::{Finding, Findings, Own, View, Violation};
use crate::map::{Map, Pos};
use crate::roster::{PeerVitals, Roster, Sightings};
use crate::rules::{Prize, Rules, WEAPON_KINDS};
use crate::stats::Stats;
use crate::transport::{Conn, Inbound, WtEndpoints};

use steps::Pending;

const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
const STEP_EVERY: Duration = Duration::from_millis(300);
/// 때리거나 거래할 때가 됐는지 살피는 간격.
const ACT_EVERY: Duration = Duration::from_millis(100);
const PING_EVERY: Duration = Duration::from_secs(5);
/// 화면을 다른 봇들의 실제 자리와 견주는 간격.
const AUDIT_EVERY: Duration = Duration::from_secs(5);
/// 갑자기 나타난 뒤 모두의 화면에 보일 때까지 넉넉히 기다리는 시간.
const LISTED_AFTER: Duration = Duration::from_secs(5);
const MAX_UNACKED: usize = 3;
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
/// 마을에서 바쁘게 지내는 봇이 1분에 하는 말. 가끔 채팅 제한에도 걸린다.
const TOWN_CHAT_RATE: f64 = 20.0;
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
    /// 뛰어들어 줄 서 있던 걸음이 버려졌다. 그 거절은 서버 탓이 아니다.
    leapt: bool,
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
            own: Own::new(&shared.rules),
            found: Findings::default(),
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
            leapt: false,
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
        let mut acts = interval(ACT_EVERY);
        acts.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pings = interval(PING_EVERY);
        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut audits = interval_at(Instant::now() + AUDIT_EVERY, AUDIT_EVERY);
        audits.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut chat_at = self.next_chat();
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
        self.was_dead = self.own.is_dead();
        if datagram {
            self.view
                .datagram(payload.len(), tick, &msgs, &mut self.found);
        } else {
            let dealing = self.own.gear().deal().is_some();
            self.own.frame(tick, &msgs, &self.view, &mut self.found);
            self.view.reliable(tick, &msgs, &mut self.found);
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
        let Some(me) = self.own.stats() else {
            return;
        };
        let mut now = PeerVitals {
            level: me.level,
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
        self.shared.stats.levels[self.id].store(me.level, Relaxed);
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
                if self.was_dead {
                    self.died_at = None;
                    self.appear((x, y));
                } else {
                    self.leapt = !self.pending.is_empty();
                    self.stand((x, y));
                }
                self.move_to((x, y));
            }
            ServerMsg::Death { id } if self.view.is_self(id) => {
                self.died_at = Some(Instant::now());
                self.unproven = true;
                self.count(&stats.hunting.deaths, 1);
            }
            ServerMsg::Hit { src, dst, kind, .. }
                if self.view.is_self(dst) && kind != hit_kind::HEAL =>
            {
                self.brain.hurt_by(src);
            }
            ServerMsg::Reward { exp, gold, help } => {
                self.count(&stats.rewards[self.id], 1);
                self.count(&stats.hunting.exp, exp.into());
                // 보상과 함께 오른 레벨은 이미 적혀 있으므로 그 앞의 레벨로도 본다.
                let level = self.own.stats().map_or(1, |me| me.level);
                let is_boss =
                    |level| self.shared.rules.prize(level, exp, gold, help) == Some(Prize::Boss);
                if is_boss(level) || is_boss(level.saturating_sub(1).max(1)) {
                    self.count(&stats.boss.rewards, 1);
                }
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
        if self.own.is_dead() {
            return None;
        }
        let (brain, scene) = self.mind();
        let act = brain.next_act(scene)?;
        let stats = &self.shared.stats;
        let counter = match act {
            ClientMsg::Attack { .. } => &stats.hunting.attacks,
            ClientMsg::Skill { .. } => &stats.hunting.skills,
            ClientMsg::Swap {} => &stats.trading.swaps,
            ClientMsg::UsePotion { .. } => &stats.trading.potions,
            ClientMsg::Enhance { .. } => &stats.trading.enhances,
            ClientMsg::Equip { .. } | ClientMsg::Unequip { .. } => &stats.trading.fittings,
            ClientMsg::Block { .. } => &stats.trading.blocks,
            _ => &stats.trading.sales,
        };
        self.count(counter, 1);
        self.own.asked(&act);
        Some(act)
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
            Behavior::Town => self.shared.chat_rate.max(TOWN_CHAT_RATE),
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
