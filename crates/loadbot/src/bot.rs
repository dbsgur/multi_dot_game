//! 봇 하나의 접속부터 종료까지.

use std::collections::VecDeque;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use protocol::{ClientMsg, PROTOCOL_VERSION, ServerMsg, encode_client};
use rand::rngs::SmallRng;
use rand::{RngExt, SeedableRng};
use tokio::sync::watch;
use tokio::time::{Instant, MissedTickBehavior, interval, interval_at, sleep_until, timeout};

use crate::api::{Api, describe};
use crate::behavior::{Behavior, Brain};
use crate::check::{Finding, View, Violation};
use crate::map::{Map, Pos, step};
use crate::roster::Roster;
use crate::stats::Stats;
use crate::transport::{Conn, Inbound, WtEndpoints};

const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
const STEP_EVERY: Duration = Duration::from_millis(300);
const PING_EVERY: Duration = Duration::from_secs(5);
/// 화면을 다른 봇들의 실제 자리와 견주는 간격.
const AUDIT_EVERY: Duration = Duration::from_secs(5);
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
    pub stats: Stats,
    pub roster: Roster,
    pub behavior: Behavior,
    /// 분당 채팅 수.
    pub chat_rate: f64,
    /// 실행할 때마다 달라 이전 실행의 닉네임과 겹치지 않게 한다.
    pub name_tag: u32,
    pub wt: Option<WtEndpoints>,
}

pub async fn run(shared: &Shared, id: usize, use_wt: bool, mut stop: watch::Receiver<bool>) {
    let mut bot = Bot::new(shared, id);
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
    view: View,
    found: Vec<Finding>,
    brain: Brain,
    rng: SmallRng,
    welcomed: bool,
    dead: bool,
    /// 아직 답을 못 받은 이동까지 반영한 자리.
    at: Pos,
    /// 서버가 마지막으로 알려 준 내 자리.
    confirmed: Pos,
    /// 접속한 지 조금 지나 모두에게 보여야 하는 때가 됐는지.
    listed: bool,
    pending: VecDeque<Pending>,
    next_seq: u16,
    /// 거절당한 뒤 이미 보낸 이동의 답이 모두 올 때까지 새로 보내지 않는다.
    resync: bool,
    ping: Option<Ping>,
    started: Instant,
}

impl<'a> Bot<'a> {
    fn new(shared: &'a Shared, id: usize) -> Self {
        let mut rng = SmallRng::seed_from_u64(id as u64);
        Self {
            id,
            shared,
            view: View::default(),
            found: Vec::new(),
            brain: Brain::new(shared.behavior, SmallRng::seed_from_u64(rng.random())),
            rng,
            welcomed: false,
            dead: false,
            at: (0, 0),
            confirmed: (0, 0),
            listed: false,
            pending: VecDeque::with_capacity(MAX_UNACKED),
            next_seq: 1,
            resync: false,
            ping: None,
            started: Instant::now(),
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
        let mut pings = interval(PING_EVERY);
        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut audits = interval_at(Instant::now() + AUDIT_EVERY, AUDIT_EVERY);
        audits.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut chat_at = self.next_chat();

        loop {
            let msg = tokio::select! {
                inbound = conn.recv() => {
                    self.receive(inbound?)?;
                    None
                }
                _ = steps.tick() => self.next_step(),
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
        if datagram {
            self.view
                .datagram(payload.len(), tick, &msgs, &mut self.found);
        } else {
            self.view.reliable(tick, &msgs, &mut self.found);
        }
        self.report_found();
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
        self.listed = true;
        self.stand(self.confirmed);
        let others = self.shared.roster.others(self.id);
        self.view.audit(self.confirmed, others, &mut self.found);
        self.report_found();
    }

    /// 서버가 알려 준 내 자리를 다른 봇들이 볼 수 있게 적어 둔다.
    fn stand(&mut self, at: Pos) {
        self.confirmed = at;
        if self.listed
            && let Some(id) = self.view.self_id()
        {
            self.shared.roster.set(self.id, id, at);
        }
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
                self.stand((x, y));
                self.welcomed = true;
            }
            ServerMsg::StepAck { seq, x, y, ok } => self.on_ack(seq, (x, y), ok),
            ServerMsg::Teleport { id, x, y } if self.view.is_self(id) => {
                self.dead = false;
                self.stand((x, y));
                self.move_to((x, y));
            }
            ServerMsg::Death { id } if self.view.is_self(id) => self.dead = true,
            ServerMsg::Pong { t } => match self.ping.take_if(|ping| ping.t == t) {
                Some(ping) if self.shared.stats.is_measuring() => {
                    self.shared.stats.ping.record(ping.sent.elapsed());
                }
                Some(_) => {}
                None => self.violation(Violation::UnexpectedPong, format!("t {t}")),
            },
            ServerMsg::Reject { code } => self.shared.stats.rejected(code),
            ServerMsg::Kick { reason, text } => bail!("Kick {reason} {text}"),
            _ => {}
        }
        Ok(())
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
            stats.step_rejected.fetch_add(u64::from(!ok), Relaxed);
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
    }

    fn next_step(&mut self) -> Option<ClientMsg> {
        self.check_overdue();
        if self.dead
            || self.pending.len() >= MAX_UNACKED
            || (self.resync && !self.pending.is_empty())
        {
            return None;
        }
        self.resync = false;
        let dir = self.brain.next_dir(self.at, &self.shared.map)?;
        self.at = step(self.at, dir)?;
        let seq = self.next_seq;
        self.next_seq = seq.wrapping_add(1);
        self.pending.push_back(Pending {
            seq,
            sent: Instant::now(),
            to: self.at,
            overdue: false,
        });
        if self.shared.stats.is_measuring() {
            self.shared.stats.steps.fetch_add(1, Relaxed);
        }
        Some(ClientMsg::Step { seq, dir })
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
            stats: Stats::new(1),
            roster: Roster::new(1),
            behavior: Behavior::Walk,
            chat_rate: 0.0,
            name_tag: 0,
            wt: None,
        }
    }

    fn walking(shared: &Shared) -> Bot<'_> {
        let mut bot = Bot::new(shared, 0);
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
}
