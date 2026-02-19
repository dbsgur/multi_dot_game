use protocol::{ServerMsg, channel, decode_frame, reject};
use world::{Config, Map, Pos};

use super::*;
use crate::desk::{self, Inbox};

struct Fixture {
    game: Game,
    saves: mpsc::UnboundedReceiver<SaveRequest>,
    inbox: Inbox,
}

struct TestClient {
    session: SessionKey,
    packets: mpsc::Receiver<Packet>,
    kick: mpsc::Receiver<Goodbye>,
}

fn fixture() -> Fixture {
    let map = Map::load(include_bytes!("../../../../shared/map.bin")).unwrap();
    let config = Config {
        max_players: 10,
        seed: 1,
        boss_first_ticks: None,
    };
    let (tx, saves) = mpsc::unbounded_channel();
    let (desk, inbox) = desk::open();
    let game = Game::new(World::new(config, map), tx, desk, Arc::default(), 0);
    Fixture { game, saves, inbox }
}

/// 몬스터가 오지 않는 마을 광장.
fn save_at(x: u8) -> CharacterSave {
    CharacterSave {
        pos: Some(Pos::new(x, 128)),
        ..CharacterSave::new_guest("가나".into(), 2)
    }
}

/// 토큰은 캐릭터의 번호와 같다.
fn login(character: CharacterId, save: CharacterSave) -> Login {
    Login {
        character,
        token: TokenHash::of(&character.to_string()),
        save,
        mute: None,
    }
}

impl Fixture {
    fn evict(&mut self, character: CharacterId) -> Option<CharacterSave> {
        let (reply, mut answer) = oneshot::channel();
        self.game.handle(Command::Evict { character, reply });
        answer.try_recv().unwrap()
    }

    fn join(&mut self, character: CharacterId, save: CharacterSave, queue: usize) -> TestClient {
        self.join_as(login(character, save), queue)
    }

    fn join_as(&mut self, login: Login, queue: usize) -> TestClient {
        let (packet_tx, packets) = mpsc::channel(queue);
        let (kick_tx, kick) = mpsc::channel(1);
        let client = ClientLink {
            datagrams: false,
            packets: packet_tx,
            kick: kick_tx,
        };
        let session = self.game.join(login, client).unwrap();
        TestClient {
            session,
            packets,
            kick,
        }
    }

    fn send(&mut self, client: &TestClient, msg: ClientMsg) {
        let session = client.session;
        self.game.handle(Command::Message { session, msg });
    }

    fn chat(&mut self, client: &TestClient, text: &str) {
        let text = text.to_owned();
        self.send(client, ClientMsg::Chat { text });
    }
}

impl TestClient {
    /// 그동안 온 메시지 전부.
    fn read(&mut self) -> Vec<ServerMsg> {
        let packets = std::iter::from_fn(|| self.packets.try_recv().ok());
        let frames = packets.map(|packet| match packet {
            Packet::Frame(frame) | Packet::Datagram(frame) => decode_frame(&frame).unwrap().1,
        });
        frames.flatten().collect()
    }

    /// 그동안 온 채팅마다 (채널, 글).
    fn heard(&mut self) -> Vec<(u8, String)> {
        let chat = |msg| match msg {
            ServerMsg::Chat { channel, text, .. } => Some((channel, text)),
            _ => None,
        };
        self.read().into_iter().filter_map(chat).collect()
    }

    fn kicked(&mut self) -> Option<u8> {
        self.kick.try_recv().ok().map(|goodbye| goodbye.reason)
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
    assert_eq!(first.kicked(), Some(kick::REPLACED));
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
    assert_eq!(slow.kicked(), Some(kick::SLOW));
    assert_eq!(ok.kicked(), None);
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
        login: Box::new(login(1, save_at(126))),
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
    assert_eq!(run(&mut f), 0, "들어오기만 했으면 저장하지 않는다");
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

#[test]
fn registering_or_gaining_rights_in_play_is_kept_and_not_saved() {
    let mut f = fixture();
    let mut client = f.join(1, save_at(126), 8);
    f.game.handle(Command::Registered { character: 1 });
    f.game.handle(Command::SetAdmin {
        character: 1,
        admin: true,
    });
    for _ in 0..SAVE_EVERY {
        f.game.tick();
        client.read();
    }
    assert!(f.saves.try_recv().is_err(), "게임이 저장할 값이 아니다");
    let kept = f.evict(1).unwrap();
    assert!(!kept.guest && kept.admin);
}

#[test]
fn a_new_token_keeps_its_own_connection_and_ends_the_others() {
    let mut f = fixture();
    let token = |name: &str| TokenHash::of(name);
    let reissue = |f: &mut Fixture, old: &str, new: &str| {
        f.game.handle(Command::Reissue {
            character: 1,
            old: token(old),
            new: token(new),
        });
    };
    let mut client = f.join(1, save_at(126), 8);
    reissue(&mut f, "1", "가입");
    reissue(&mut f, "가입", "새 비밀번호");
    assert_eq!(client.kicked(), None);
    reissue(&mut f, "다른 기기", "그 기기의 새 토큰");
    assert_eq!(client.kicked(), Some(kick::BAD_TOKEN));
    assert_eq!(f.game.world.online(), 0);
}

#[test]
fn a_deleted_character_is_dropped_and_forgotten() {
    let mut f = fixture();
    let delete = |f: &mut Fixture, character| {
        f.game.handle(Command::Deleted {
            character,
            name: "가나".into(),
        });
    };
    let mut client = f.join(1, save_at(126), 8);
    f.chat(&client, "하던 말");
    delete(&mut f, 1);
    assert_eq!(client.kicked(), Some(kick::DELETED));
    assert_eq!(f.evict(1), None, "저장을 기다리는 상태로 되살아나지 않는다");
    assert!(f.game.world.chat_log("가나").is_empty());

    // 나간 뒤 저장이 끝나기 전에 탈퇴해도 같다.
    let client = f.join(2, save_at(126), 8);
    f.chat(&client, "하던 말");
    f.game.handle(Command::Leave {
        session: client.session,
    });
    assert_eq!(f.game.world.chat_log("가나"), ["하던 말"]);
    delete(&mut f, 2);
    assert_eq!(f.evict(2), None);
    assert!(f.game.world.chat_log("가나").is_empty());
}

#[test]
fn a_mute_lasts_through_a_reconnection() {
    let mut f = fixture();
    let mute = Penalty {
        left: Duration::from_millis(1950),
        reason: "도배".into(),
    };
    let muted = Login {
        mute: Some(mute),
        ..login(1, save_at(126))
    };
    let mut client = f.join_as(muted, 64);
    f.game.tick();
    let told = client.heard();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].0 == channel::SYSTEM && told[0].1.contains("도배"));

    let refused = ServerMsg::Reject {
        code: reject::MUTED,
    };
    for _ in 0..19 {
        f.chat(&client, "안녕");
        f.game.tick();
        assert!(client.read().contains(&refused));
    }
    f.chat(&client, "안녕");
    f.game.tick();
    assert_eq!(client.heard(), [(channel::SAY, "안녕".to_owned())]);

    f.game.handle(Command::Mute {
        character: 1,
        mute: Some(Penalty {
            left: Duration::from_secs(u64::MAX / 1000),
            reason: String::new(),
        }),
    });
    f.game.handle(Command::Mute {
        character: 1,
        mute: None,
    });
    f.chat(&client, "또 안녕");
    f.game.tick();
    let last = client.heard().pop();
    assert_eq!(last, Some((channel::SAY, "또 안녕".to_owned())));
}

#[test]
fn orders_are_seen_only_by_operators_and_never_said() {
    let mut f = fixture();
    let mut player = f.join(1, save_at(126), 64);
    let operator = CharacterSave {
        admin: true,
        name: "운영".into(),
        ..save_at(127)
    };
    let mut operator = f.join(2, operator, 64);
    f.game.tick();
    f.chat(&player, "/정지 운영 10");
    f.chat(&player, "  /도움");
    f.chat(&operator, "/정지 가나 10");
    f.game.tick();
    let unknown = (channel::SYSTEM, "모르는 명령입니다".to_owned());
    assert_eq!(player.heard(), [unknown.clone(), unknown]);
    assert_eq!(operator.heard(), []);
    let request = f.inbox.next_order().unwrap();
    assert!(matches!(&request.job, Job::Order { by, line }
        if by == "운영" && line == "/정지 가나 10"));
    assert!(f.inbox.next_order().is_none());

    f.game.handle(Command::Answer {
        session: request.session,
        lines: vec!["했습니다".into()],
    });
    f.game.tick();
    assert_eq!(operator.heard(), [(channel::SYSTEM, "했습니다".to_owned())]);
    assert_eq!(player.heard(), []);

    // 권한을 거두면 바로 듣지 않는다.
    f.game.handle(Command::SetAdmin {
        character: 2,
        admin: false,
    });
    f.chat(&operator, "/도움");
    assert!(f.inbox.next_order().is_none());
}

#[test]
fn a_report_carries_what_the_other_said() {
    let mut f = fixture();
    let bad = CharacterSave {
        name: "Villain".into(),
        ..save_at(127)
    };
    let (mut me, bad) = (f.join(1, save_at(126), 64), f.join(2, bad, 64));
    for i in 0..3 {
        f.chat(&bad, &format!("나쁜 말 {i}"));
    }
    f.game.handle(Command::Leave {
        session: bad.session,
    });
    let report = |reason, text: &str| ClientMsg::Report {
        name: "villain".into(),
        reason,
        text: text.into(),
    };
    f.send(&me, report(99, &"가".repeat(200)));
    let Some(Job::Report(filed)) = f.inbox.next_report().map(|request| request.job) else {
        panic!("신고가 맡겨지지 않음");
    };
    assert_eq!(filed.lines, ["나쁜 말 0", "나쁜 말 1", "나쁜 말 2"]);
    assert_eq!((filed.reporter, filed.reason), (1, report::OTHER));
    assert_eq!(filed.text.chars().count(), MAX_NOTE);

    // 답을 받기 전에 계속 보내면 더 맡지 않는다.
    f.game.tick();
    me.read();
    for _ in 0..10 {
        f.send(&me, report(0, ""));
    }
    f.game.tick();
    let mut filed = 0;
    while f.inbox.next_report().is_some() {
        filed += 1;
    }
    assert_eq!(filed, usize::from(MAX_PENDING) - 1);
    assert_eq!(me.heard().len(), 11 - usize::from(MAX_PENDING));
}
