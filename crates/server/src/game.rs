//! 게임 루프. 전용 스레드 하나가 [`World`]와 접속 목록을 혼자 가진다.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use bytes::Bytes;
use protocol::{ClientMsg, kick};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot};
use world::{CharacterSave, Output, TICK_MS, TICKS_PER_SEC, World};

use crate::metrics::Metrics;
use crate::store::{CharacterId, SaveRequest};

const TICK: Duration = Duration::from_millis(TICK_MS);
/// 밀렸을 때 따라잡는 최대 틱 수. 그보다 많이 밀린 것은 버린다.
const MAX_CATCH_UP: u32 = 5;
const SAVE_EVERY: u32 = 30 * TICKS_PER_SEC;
/// 접속 작업들이 루프로 보내는 명령이 쌓일 수 있는 수.
pub const COMMAND_QUEUE: usize = 16 * 1024;

/// 접속 하나. 번호(`id`)는 언젠가 다시 쓰이므로 `serial`로 같은 접속인지 확인한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionKey {
    id: u16,
    serial: u64,
}

pub enum Command {
    /// 이 캐릭터를 쓰던 접속이 있으면 끊는다. 아직 저장 중인 상태가 있으면 돌려주고,
    /// `None`이면 저장소에 있는 것이 최신이다.
    Evict {
        character: CharacterId,
        reply: oneshot::Sender<Option<CharacterSave>>,
    },
    /// 자리가 없으면 `None`.
    Join {
        character: CharacterId,
        save: CharacterSave,
        client: ClientLink,
        reply: oneshot::Sender<Option<SessionKey>>,
    },
    Message {
        session: SessionKey,
        msg: ClientMsg,
    },
    Leave {
        session: SessionKey,
    },
    /// 저장이 끝났다.
    Saved(Vec<(CharacterId, u64)>),
    /// 접속 중이거나 나갔지만 저장이 끝나지 않은 캐릭터들. 저장소에서 지우면 안 된다.
    Present {
        reply: oneshot::Sender<Vec<CharacterId>>,
    },
    /// 모두 끊고 저장을 맡긴 뒤 루프를 끝낸다.
    Shutdown,
}

pub enum Packet {
    /// 순서대로 반드시 도착해야 하는 프레임.
    Frame(Bytes),
    Datagram(Bytes),
}

/// 루프가 접속 작업에 말을 거는 통로.
pub struct ClientLink {
    /// 이동을 데이터그램으로 따로 보낼지.
    pub datagrams: bool,
    pub packets: mpsc::Sender<Packet>,
    /// `protocol::kick`의 이유. `packets`가 가득 차도 전할 수 있게 따로 둔다.
    pub kick: mpsc::Sender<u8>,
}

impl ClientLink {
    fn deliver(&self, output: Output<'_>) -> Result<(), TrySendError<Packet>> {
        if self.datagrams {
            for datagram in output.datagrams() {
                self.packets.try_send(Packet::Datagram(datagram.into()))?;
            }
            if let Some(frame) = output.stream_frame() {
                self.packets.try_send(Packet::Frame(frame.into()))?;
            }
        } else if let Some(frame) = output.single_frame() {
            self.packets.try_send(Packet::Frame(frame.into()))?;
        }
        Ok(())
    }
}

struct Session {
    serial: u64,
    character: CharacterId,
    client: ClientLink,
    /// 마지막으로 저장을 맡긴 상태.
    saved: CharacterSave,
}

pub struct Game {
    world: World,
    sessions: HashMap<u16, Session>,
    online: HashMap<CharacterId, u16>,
    /// 나갔지만 아직 저장이 끝나지 않은 캐릭터. 다시 들어오면 저장소 대신 이 값을 쓴다.
    leaving: HashMap<CharacterId, (u64, CharacterSave)>,
    saves: mpsc::UnboundedSender<SaveRequest>,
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
        metrics: Arc<Metrics>,
        seq_base: u64,
    ) -> Self {
        Self {
            world,
            sessions: HashMap::new(),
            online: HashMap::new(),
            leaving: HashMap::new(),
            saves,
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
                if let Some(&id) = self.online.get(&character) {
                    self.kick(id, kick::REPLACED);
                }
                let unsaved = self.leaving.get(&character).map(|(_, save)| save.clone());
                _ = reply.send(unsaved);
            }
            Command::Join {
                character,
                save,
                client,
                reply,
            } => {
                let joined = self.join(character, save, client);
                // 기다리다 포기한 접속은 `Leave`를 보내지 않으므로 여기서 내보내야 한다.
                if let Err(Some(session)) = reply.send(joined) {
                    self.end(session.id);
                }
            }
            Command::Message { session, msg } => {
                if self.is_current(session) {
                    self.world.handle(session.id, msg);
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
            Command::Shutdown => {
                let ids: Vec<u16> = self.sessions.keys().copied().collect();
                for id in ids {
                    self.kick(id, kick::SHUTDOWN);
                }
                self.metrics.online.store(0, Relaxed);
                self.stopped = true;
            }
        }
    }

    fn join(
        &mut self,
        character: CharacterId,
        save: CharacterSave,
        client: ClientLink,
    ) -> Option<SessionKey> {
        let id = self.world.join(save.clone())?;
        self.last_serial += 1;
        let serial = self.last_serial;
        self.sessions.insert(
            id,
            Session {
                serial,
                character,
                client,
                saved: save,
            },
        );
        self.online.insert(character, id);
        Some(SessionKey { id, serial })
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
            self.kick(id, kick::SLOW);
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

    fn kick(&mut self, id: u16, reason: u8) {
        if let Some(session) = self.sessions.get(&id) {
            _ = session.client.kick.try_send(reason);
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

#[cfg(test)]
mod tests {
    use world::{Config, Map, Pos};

    use super::*;

    struct Fixture {
        game: Game,
        saves: mpsc::UnboundedReceiver<SaveRequest>,
    }

    struct TestClient {
        session: SessionKey,
        packets: mpsc::Receiver<Packet>,
        kick: mpsc::Receiver<u8>,
    }

    fn fixture() -> Fixture {
        let map = Map::load(include_bytes!("../../../shared/map.bin")).unwrap();
        let config = Config {
            max_players: 10,
            seed: 1,
        };
        let (tx, saves) = mpsc::unbounded_channel();
        let game = Game::new(World::new(config, map), tx, Arc::default(), 0);
        Fixture { game, saves }
    }

    /// 몬스터가 오지 않는 마을 광장.
    fn save_at(x: u8) -> CharacterSave {
        CharacterSave {
            pos: Some(Pos::new(x, 128)),
            ..CharacterSave::new_guest("가나".into(), 0)
        }
    }

    impl Fixture {
        fn evict(&mut self, character: CharacterId) -> Option<CharacterSave> {
            let (reply, mut answer) = oneshot::channel();
            self.game.handle(Command::Evict { character, reply });
            answer.try_recv().unwrap()
        }

        fn join(
            &mut self,
            character: CharacterId,
            save: CharacterSave,
            queue: usize,
        ) -> TestClient {
            let (packet_tx, packets) = mpsc::channel(queue);
            let (kick_tx, kick) = mpsc::channel(1);
            let client = ClientLink {
                datagrams: false,
                packets: packet_tx,
                kick: kick_tx,
            };
            let session = self.game.join(character, save, client).unwrap();
            TestClient {
                session,
                packets,
                kick,
            }
        }
    }

    #[test]
    fn rejoining_before_the_save_finishes_uses_the_state_in_memory() {
        let mut f = fixture();
        assert_eq!(f.evict(1), None, "처음에는 저장소에서 읽는다");
        let first = f.join(1, save_at(126), 8);
        let step = ClientMsg::Step {
            seq: 1,
            dir: protocol::dir::RIGHT,
        };
        f.game.handle(Command::Message {
            session: first.session,
            msg: step,
        });
        f.game.tick();
        f.game.handle(Command::Leave {
            session: first.session,
        });

        let kept = f.evict(1).expect("저장이 끝나지 않았다");
        assert_eq!(kept.pos, Some(Pos::new(127, 128)));

        // 다시 들어갔다 나온 뒤에 첫 번째 저장이 끝나도 두 번째 상태를 잊지 않는다.
        let second = f.join(1, kept, 8);
        f.game.handle(Command::Leave {
            session: second.session,
        });
        let first_save = f.saves.try_recv().unwrap();
        f.game.handle(Command::Saved(vec![(1, first_save.seq)]));
        assert!(f.evict(1).is_some());

        let second_save = f.saves.try_recv().unwrap();
        f.game.handle(Command::Saved(vec![(1, second_save.seq)]));
        assert_eq!(f.evict(1), None);
    }

    #[test]
    fn a_second_login_kicks_the_first() {
        let mut f = fixture();
        let mut first = f.join(1, save_at(126), 8);
        assert!(f.evict(1).is_some());
        assert_eq!(first.kick.try_recv(), Ok(kick::REPLACED));
        let second = f.join(1, save_at(126), 8);

        // 끊긴 접속이 늦게 보낸 명령은 새 접속에 영향을 주지 않는다.
        f.game.handle(Command::Leave {
            session: first.session,
        });
        assert!(f.game.is_current(second.session));
        assert_eq!(f.game.world.online(), 1);
    }

    #[test]
    fn a_client_that_does_not_read_is_dropped_without_blocking_the_loop() {
        let mut f = fixture();
        let mut slow = f.join(1, save_at(126), 2);
        let mut ok = f.join(2, save_at(128), 8);
        for tick in 0..12 {
            if tick % 3 == 0 {
                let msg = ClientMsg::Step {
                    seq: tick,
                    dir: tick as u8 / 3 % 4,
                };
                let session = ok.session;
                f.game.handle(Command::Message { session, msg });
            }
            f.game.tick();
            while ok.packets.try_recv().is_ok() {}
        }
        assert_eq!(slow.kick.try_recv(), Ok(kick::SLOW));
        assert!(ok.kick.try_recv().is_err());
        assert_eq!(f.game.world.online(), 1);
        assert_eq!(f.game.metrics.slow_kicks.load(Relaxed), 1);
        assert!(f.evict(1).is_some(), "끊긴 캐릭터도 저장된다");
    }

    #[test]
    fn a_vanished_connection_is_cleaned_up() {
        let mut f = fixture();
        let client = f.join(1, save_at(126), 8);
        drop(client.packets);
        f.game.tick();
        assert_eq!(f.game.world.online(), 0);
    }

    #[test]
    fn a_login_that_gave_up_waiting_does_not_leave_a_ghost() {
        let mut f = fixture();
        let (packets, _packet_rx) = mpsc::channel(8);
        let (kick, _kick_rx) = mpsc::channel(1);
        let (reply, answer) = oneshot::channel();
        drop(answer);
        f.game.handle(Command::Join {
            character: 1,
            save: save_at(126),
            client: ClientLink {
                datagrams: false,
                packets,
                kick,
            },
            reply,
        });
        assert_eq!(f.game.world.online(), 0);
        assert!(f.evict(1).is_some());
    }

    #[test]
    fn players_who_left_are_present_until_they_are_saved() {
        let mut f = fixture();
        let _online = f.join(1, save_at(126), 8);
        let left = f.join(2, save_at(128), 8);
        f.game.handle(Command::Leave {
            session: left.session,
        });
        let mut present = |saved| {
            let (reply, mut answer) = oneshot::channel();
            f.game.handle(Command::Saved(saved));
            f.game.handle(Command::Present { reply });
            let mut present = answer.try_recv().unwrap();
            present.sort_unstable();
            present
        };
        assert_eq!(present(vec![]), [1, 2]);
        let seq = f.saves.try_recv().unwrap().seq;
        assert_eq!(present(vec![(2, seq)]), [1]);
    }

    #[test]
    fn changes_are_saved_every_30_seconds() {
        let mut f = fixture();
        let mut client = f.join(1, save_at(126), 8);
        let mut run = |f: &mut Fixture| {
            for _ in 0..SAVE_EVERY {
                f.game.tick();
                while client.packets.try_recv().is_ok() {}
            }
            std::iter::from_fn(|| f.saves.try_recv().ok()).count()
        };
        // 들어오면서 최대치로 맞춘 체력이 먼저 한 번 저장된다.
        run(&mut f);
        assert_eq!(run(&mut f), 0, "바뀐 것이 없으면 저장하지 않는다");
        let msg = ClientMsg::Step {
            seq: 1,
            dir: protocol::dir::UP,
        };
        f.game.handle(Command::Message {
            session: client.session,
            msg,
        });
        assert_eq!(run(&mut f), 1);
        assert_eq!(run(&mut f), 0);
    }
}
