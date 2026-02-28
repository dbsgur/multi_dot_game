//! 게임 루프. 전용 스레드 하나가 [`World`]와 접속 목록을 혼자 가진다.

mod command;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use protocol::{ClientMsg, kick, report};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot};
use world::{CharacterSave, TICK_MS, TICKS_PER_SEC, World};

use crate::desk::{Desk, Job, Request};
use crate::metrics::Metrics;
use crate::store::{CharacterId, NewReport, Penalty, SaveRequest, TokenHash};
use crate::text::{MAX_NOTE, one_line, penalty_text};
pub use command::{COMMAND_QUEUE, ClientLink, Command, Goodbye, Login, Packet, SessionKey};

const TICK: Duration = Duration::from_millis(TICK_MS);
/// 밀렸을 때 따라잡는 최대 틱 수. 그보다 많이 밀린 것은 버린다.
const MAX_CATCH_UP: u32 = 5;
const SAVE_EVERY: u32 = 30 * TICKS_PER_SEC;
/// 한 사람이 답을 기다리는 동안 창구에 맡겨 둘 수 있는 일의 수.
const MAX_PENDING: u8 = 5;

struct Session {
    serial: u64,
    character: CharacterId,
    client: ClientLink,
    token: TokenHash,
    /// 마지막으로 저장을 맡긴 상태. 저장할 것이 없으면 들어왔을 때의 상태다.
    saved: CharacterSave,
    /// 창구(`desk`)에 맡기고 답을 기다리는 일의 수.
    pending: u8,
}

pub struct Game {
    world: World,
    sessions: HashMap<u16, Session>,
    online: HashMap<CharacterId, u16>,
    /// 나갔지만 아직 저장이 끝나지 않은 캐릭터. 다시 들어오면 저장소 대신 이 값을 쓴다.
    leaving: HashMap<CharacterId, (u64, CharacterSave)>,
    saves: mpsc::UnboundedSender<SaveRequest>,
    desk: Desk,
    metrics: Arc<Metrics>,
    last_serial: u64,
    last_save: u64,
    stopped: bool,
}

impl Game {
    /// 저장 요청의 번호는 `seq_base`보다 큰 것부터 쓴다.
    pub fn new(
        world: World,
        saves: mpsc::UnboundedSender<SaveRequest>,
        desk: Desk,
        metrics: Arc<Metrics>,
        seq_base: u64,
    ) -> Self {
        Self {
            world,
            sessions: HashMap::new(),
            online: HashMap::new(),
            leaving: HashMap::new(),
            saves,
            desk,
            metrics,
            last_serial: 0,
            last_save: seq_base,
            stopped: false,
        }
    }

    /// 루프를 시작한다. 루프가 어떤 이유로든 끝나면 돌려준 채널이 닫힌다.
    pub fn spawn(
        self,
        commands: mpsc::Receiver<Command>,
    ) -> std::io::Result<oneshot::Receiver<()>> {
        let (alive, ended) = oneshot::channel();
        std::thread::Builder::new()
            .name("game".into())
            .spawn(move || {
                let _alive = alive;
                self.run(commands);
            })?;
        Ok(ended)
    }

    fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        let mut due = Instant::now() + TICK;
        loop {
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let started = Instant::now();
            let behind = started.duration_since(due);
            if behind > TICK * MAX_CATCH_UP {
                let dropped = (behind.as_nanos() / TICK.as_nanos()) as u32 - MAX_CATCH_UP + 1;
                due += TICK * dropped;
                self.metrics
                    .ticks_dropped
                    .fetch_add(u64::from(dropped), Relaxed);
            }

            // 처리하는 동안 새로 들어온 것은 다음 틱에 맡긴다.
            for _ in 0..commands.len() {
                match commands.try_recv() {
                    Ok(command) => self.handle(command),
                    Err(_) => break,
                }
                if self.stopped {
                    return;
                }
            }
            self.tick();

            let took = started.elapsed();
            self.metrics.record_tick(took, behind);
            if took > TICK {
                self.metrics.tick_overruns.fetch_add(1, Relaxed);
            }
            due += TICK;
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Evict { character, reply } => {
                self.kick_character(character, kick::REPLACED.into());
                let unsaved = self.leaving.get(&character).map(|(_, save)| save.clone());
                _ = reply.send(unsaved);
            }
            Command::Join {
                login,
                client,
                reply,
            } => {
                let joined = self.join(*login, client);
                // 기다리다 포기한 접속은 `Leave`를 보내지 않으므로 여기서 내보내야 한다.
                if let Err(Some(session)) = reply.send(joined) {
                    self.end(session.id);
                }
            }
            Command::Message { session, msg } => {
                if self.is_current(session) {
                    self.message(session, msg);
                }
            }
            Command::Leave { session } => {
                if self.is_current(session) {
                    self.end(session.id);
                }
            }
            Command::Saved(saved) => {
                for (character, seq) in saved {
                    if self.leaving.get(&character).is_some_and(|l| l.0 == seq) {
                        self.leaving.remove(&character);
                    }
                }
            }
            Command::Present { reply } => {
                let present = self.online.keys().chain(self.leaving.keys());
                _ = reply.send(present.copied().collect());
            }
            Command::Reissue {
                character,
                old,
                new,
            } => match self.session_of(character) {
                Some((_, session)) if session.token == old => session.token = new,
                Some(_) => self.kick_character(character, kick::BAD_TOKEN.into()),
                None => {}
            },
            Command::Registered { character } => {
                if let Some((id, session)) = self.session_of(character) {
                    session.saved.guest = false;
                    self.world.set_guest(id, false);
                }
            }
            Command::SetAdmin { character, admin } => {
                if let Some((id, session)) = self.session_of(character) {
                    session.saved.admin = admin;
                    let serial = session.serial;
                    self.world.set_admin(id, admin);
                    let text = match admin {
                        true => "운영자가 되었습니다. /도움을 입력하면 명령을 볼 수 있습니다.",
                        false => "운영자 권한이 없어졌습니다.",
                    };
                    self.world.tell(id, text);
                    if admin {
                        self.ask(SessionKey { id, serial }, Job::Backlog);
                    }
                }
            }
            Command::Mute { character, mute } => {
                if let Some(&id) = self.online.get(&character) {
                    match mute {
                        Some(mute) => self.mute(id, &mute),
                        None => {
                            self.world.mute(id, 0);
                            self.world.tell(id, "이제 말할 수 있습니다.");
                        }
                    }
                }
            }
            Command::Kick { character, goodbye } => self.kick_character(character, goodbye),
            Command::Deleted { character, name } => {
                if let Some(&id) = self.online.get(&character) {
                    self.kick(id, kick::DELETED.into());
                }
                // 방금 맡긴 저장은 지워진 줄을 찾지 못하고 끝난다.
                self.leaving.remove(&character);
                self.world.forget_withdrawn(&name);
            }
            Command::Expel {
                name,
                goodbye,
                reply,
            } => {
                let found = self.world.find(&name);
                let name = found.and_then(|id| self.world.name(id).map(str::to_owned));
                if let Some(id) = found {
                    self.kick(id, goodbye);
                }
                _ = reply.send(name);
            }
            Command::IsOnline { character, reply } => {
                _ = reply.send(self.online.contains_key(&character));
            }
            Command::Answer { session, lines } => {
                if self.is_current(session) {
                    if let Some(session) = self.sessions.get_mut(&session.id) {
                        session.pending -= 1;
                    }
                    for line in lines {
                        self.world.tell(session.id, &line);
                    }
                }
            }
            Command::Notice(text) => self.world.notice(&text),
            Command::TellOperators(text) => {
                for (&id, session) in &self.sessions {
                    if session.saved.admin {
                        self.world.tell(id, &text);
                    }
                }
            }
            Command::Shutdown => {
                let ids: Vec<u16> = self.sessions.keys().copied().collect();
                for id in ids {
                    self.kick(id, kick::SHUTDOWN.into());
                }
                self.metrics.online.store(0, Relaxed);
                self.stopped = true;
            }
        }
    }

    fn join(&mut self, login: Login, client: ClientLink) -> Option<SessionKey> {
        let id = self.world.join(login.save)?;
        self.last_serial += 1;
        let serial = self.last_serial;
        // 최대치를 넘는 체력처럼 들어오면서 바로잡은 것은 다음에 바뀔 때 함께 저장한다.
        let saved = self.world.save(id)?;
        let session = SessionKey { id, serial };
        let admin = saved.admin;
        self.sessions.insert(
            id,
            Session {
                serial,
                character: login.character,
                client,
                token: login.token,
                saved,
                pending: 0,
            },
        );
        self.online.insert(login.character, id);
        if let Some(mute) = &login.mute {
            self.mute(id, mute);
        }
        if admin {
            self.ask(session, Job::Backlog);
        }
        Some(session)
    }

    fn mute(&mut self, id: u16, mute: &Penalty) {
        let ticks = mute.left.as_millis().div_ceil(TICK.as_millis());
        self.world
            .mute(id, u32::try_from(ticks).unwrap_or(u32::MAX));
        let text = penalty_text("운영자가 채팅을 막았습니다.", mute);
        self.world.tell(id, &text);
    }

    /// 접속해 있는 사람이 보낸 것. 저장소가 필요한 일은 여기서 하지 않고 맡긴다.
    fn message(&mut self, session: SessionKey, msg: ClientMsg) {
        match msg {
            ClientMsg::Chat { text } if text.trim_start().starts_with('/') => {
                // 다른 사람에게는 명령이 있다는 것도 알리지 않는다.
                if !self.sessions[&session.id].saved.admin {
                    return self.world.tell(session.id, "모르는 명령입니다");
                }
                let by = self.world.name(session.id).unwrap_or_default().to_owned();
                self.ask_or_refuse(session, Job::Order { by, line: text });
            }
            ClientMsg::Report { name, reason, text } => {
                let report = NewReport {
                    reporter: self.sessions[&session.id].character,
                    lines: self.world.chat_log(&name),
                    target: name,
                    reason: reason.min(report::OTHER),
                    text: one_line(&text, MAX_NOTE),
                };
                self.ask_or_refuse(session, Job::Report(report));
            }
            msg => self.world.handle(session.id, msg),
        }
    }

    /// 창구에 맡긴다. 맡기지 못했으면 `false`.
    fn ask(&mut self, key: SessionKey, job: Job) -> bool {
        let Some(session) = self.sessions.get_mut(&key.id) else {
            return false;
        };
        let request = Request { session: key, job };
        let accepted = session.pending < MAX_PENDING && self.desk.try_send(request);
        session.pending += u8::from(accepted);
        accepted
    }

    fn ask_or_refuse(&mut self, key: SessionKey, job: Job) {
        if !self.ask(key, job) {
            let text = "지금은 처리할 수 없습니다. 잠시 뒤 다시 해 주세요.";
            self.world.tell(key.id, text);
        }
    }

    fn session_of(&mut self, character: CharacterId) -> Option<(u16, &mut Session)> {
        let id = *self.online.get(&character)?;
        Some((id, self.sessions.get_mut(&id)?))
    }

    fn is_current(&self, session: SessionKey) -> bool {
        self.sessions
            .get(&session.id)
            .is_some_and(|s| s.serial == session.serial)
    }

    fn tick(&mut self) {
        let mut slow = Vec::new();
        let mut gone = Vec::new();
        self.world.tick(|id, output| {
            let Some(session) = self.sessions.get(&id) else {
                return;
            };
            match session.client.deliver(output) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => slow.push(id),
                Err(TrySendError::Closed(_)) => gone.push(id),
            }
        });
        for id in slow {
            self.metrics.slow_kicks.fetch_add(1, Relaxed);
            self.kick(id, kick::SLOW.into());
        }
        for id in gone {
            self.end(id);
        }

        self.save_changed();
        self.metrics
            .online
            .store(self.world.online() as u64, Relaxed);
    }

    /// 한꺼번에 몰리지 않게 틱마다 일부만 저장한다.
    fn save_changed(&mut self) {
        let tick = self.world.current_tick();
        for (&id, session) in &mut self.sessions {
            if !(tick + u32::from(id)).is_multiple_of(SAVE_EVERY) {
                continue;
            }
            if let Some(save) = self.world.save(id)
                && save != session.saved
            {
                session.saved = save.clone();
                self.last_save += 1;
                _ = self.saves.send(SaveRequest {
                    character: session.character,
                    seq: self.last_save,
                    save,
                    since: Instant::now(),
                });
            }
        }
    }

    fn kick_character(&mut self, character: CharacterId, goodbye: Goodbye) {
        if let Some(&id) = self.online.get(&character) {
            self.kick(id, goodbye);
        }
    }

    fn kick(&mut self, id: u16, goodbye: Goodbye) {
        if let Some(session) = self.sessions.get(&id) {
            _ = session.client.kick.try_send(goodbye);
        }
        self.end(id);
    }

    fn end(&mut self, id: u16) {
        let Some(session) = self.sessions.remove(&id) else {
            return;
        };
        self.online.remove(&session.character);
        let Some(save) = self.world.leave(id) else {
            return;
        };
        self.last_save += 1;
        let seq = self.last_save;
        self.leaving.insert(session.character, (seq, save.clone()));
        _ = self.saves.send(SaveRequest {
            character: session.character,
            seq,
            save,
            since: Instant::now(),
        });
    }
}
