//! 브라우저 구현과 맞춰 보는 표준 예시. 형식을 바꿨다면
//! `UPDATE_VECTORS=1 cargo test -p protocol`로 다시 만든다.

use protocol::*;

const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../shared/protocol-vectors.json"
);

/// 부분마다 다른 번호를 적은 겉모습.
const LOOK: u32 = look::RACE.put(2)
    | look::SEX.put(1)
    | look::HAIR.put(21)
    | look::HAIR_COLOR.put(9)
    | look::OUTFIT.put(1)
    | look::OUTFIT_COLOR.put(13);

fn client_samples() -> Vec<ClientMsg> {
    vec![
        ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            token: "abc123".into(),
        },
        ClientMsg::Step {
            seq: 0xBEEF,
            dir: dir::RIGHT,
        },
        ClientMsg::Chat {
            text: "안녕! 🐉".into(),
        },
        ClientMsg::Attack { target: 513 },
        ClientMsg::Skill {
            skill: 72,
            target: 7,
        },
        ClientMsg::Equip {
            uid: 70_000,
            slot: slot::SPARE,
        },
        ClientMsg::Unequip { uid: 1 },
        ClientMsg::Sell { uid: 2 },
        ClientMsg::Enhance { uid: u32::MAX },
        ClientMsg::Buy {
            entry: 3,
            count: 10,
        },
        ClientMsg::UsePotion { kind: 1 },
        ClientMsg::Ping { t: 0x0102_0304 },
        ClientMsg::Block {
            name: "도배꾼".into(),
            on: true,
        },
        ClientMsg::Report {
            name: "도배꾼".into(),
            reason: report::CHEATING,
            text: String::new(),
        },
        ClientMsg::Swap { slot: slot::EXTRA },
        ClientMsg::Rebirth {
            boon: boon::COOLDOWN,
            weapon: 2,
        },
        ClientMsg::Travel { zone: 4 },
        ClientMsg::Look { look: LOOK },
    ]
}

fn server_samples() -> Vec<ServerMsg> {
    vec![
        ServerMsg::Welcome {
            version: 3,
            self_id: 300,
            map_hash: 0xDEAD_BEEF,
            x: 128,
            y: 127,
            dir: dir::DOWN,
            guest: true,
            admin: false,
            look: LOOK,
            name: "나그네".into(),
        },
        ServerMsg::EnterPlayer {
            id: 301,
            x: -448,
            y: 607,
            dir: dir::LEFT,
            level: 30,
            hp_pct: 55,
            weapon: 4,
            weapon_plus: 999,
            armor: 171,
            accessory: 0,
            flags: player_flag::DEAD | player_flag::ADMIN,
            rebirths: 3,
            step_ms: 200,
            look: LOOK,
            name: "검객1".into(),
        },
        ServerMsg::EnterMonster {
            id: 9,
            kind: 3,
            x: 1,
            y: 2,
            dir: dir::UP,
            hp_pct: 100,
        },
        ServerMsg::Leave {
            ids: vec![1, 256, 65535],
        },
        ServerMsg::Moves {
            moves: vec![
                Move {
                    id: 1,
                    x: 2,
                    y: 3,
                    dir: 0,
                },
                Move {
                    id: 4097,
                    x: 703,
                    y: -352,
                    dir: 3,
                },
            ],
        },
        ServerMsg::StepAck {
            seq: 65535,
            x: 10,
            y: 11,
            ok: false,
        },
        ServerMsg::Teleport {
            id: 5,
            x: 128,
            y: 128,
        },
        ServerMsg::Chat {
            channel: channel::SAY,
            id: 5,
            name: "나그네".into(),
            text: "여기 자리 있나요?".into(),
        },
        ServerMsg::Stats {
            level: 7,
            exp: 123_456,
            exp_need: 980,
            hp: 1,
            max_hp: 70_000,
            mp: 40,
            max_mp: 50,
            atk: 930_739,
            def: 12,
            gold: 4_000_000_000,
            hp_potion: 9,
            mp_potion: 0,
        },
        ServerMsg::Hit {
            src: 5,
            dst: 9,
            amount: 70_000,
            kind: hit_kind::SKILL,
            hp_pct: 0,
        },
        ServerMsg::Death { id: 9 },
        ServerMsg::SkillFx {
            src: 5,
            skill: 4,
            x: 7,
            y: 8,
        },
        ServerMsg::Inventory {
            items: vec![
                ItemStack {
                    uid: 1,
                    item: 24,
                    plus: 999,
                    slot: slot::MAIN,
                },
                ItemStack {
                    uid: 65_536,
                    item: 1,
                    plus: 0,
                    slot: slot::BAG,
                },
            ],
        },
        ServerMsg::Loot { uid: 3, item: 12 },
        ServerMsg::Reward {
            exp: 95,
            gold: 31,
            help: true,
        },
        ServerMsg::LevelUp { id: 5, level: 8 },
        ServerMsg::Boss {
            state: boss_state::ALIVE,
            next_in: 0,
            id: 77,
            x: 228,
            y: 236,
            hp: 120_000,
            max_hp: 250_000,
        },
        ServerMsg::Cooldown {
            skill: 8,
            ms: 90_000,
        },
        ServerMsg::Pong { t: 0x0102_0304 },
        ServerMsg::Kick {
            reason: kick::REPLACED,
            text: "다른 곳에서 접속했습니다".into(),
        },
        ServerMsg::Reject {
            code: reject::NOT_IN_TOWN,
        },
        ServerMsg::Enhanced {
            uid: 1,
            ok: true,
            plus: 300,
        },
        ServerMsg::Status {
            id: 9,
            status: status::FREEZE,
            value: 0,
            ms: 2000,
            src: 5,
        },
        ServerMsg::Status {
            id: 5,
            status: status::RAIN,
            value: 0,
            ms: 10_000,
            src: 5,
        },
        ServerMsg::Weapon {
            id: 5,
            item: 54,
            plus: 300,
        },
        ServerMsg::Focus {
            counts: vec![0, 2, 0, 0, 0, 0, 0, 0, 0],
            band: 130,
        },
        ServerMsg::Slam {
            x: 228,
            y: 236,
            radius: 3,
            ms: 1500,
        },
        ServerMsg::BossPoints { points: 3, need: 6 },
        ServerMsg::AutoSold {
            item: 1,
            plus: 0,
            gold: 10,
        },
        ServerMsg::Blocked {
            names: vec!["도배꾼".into(), "x1".into()],
        },
        ServerMsg::Reborn {
            id: 300,
            rebirths: 7,
            step_ms: 150,
        },
        ServerMsg::Boons {
            slots: 2,
            speed: 1,
            cooldowns: vec![0, 3, 0, 0, 0, 0, 0, 0, 1],
            powers: vec![0, 300, 0, 0, 0, 0, 0, 0, 65535],
        },
        ServerMsg::Visited { zones: 0b101 },
        ServerMsg::Look {
            id: 301,
            look: LOOK,
        },
        ServerMsg::Gear {
            id: 301,
            armor: 0,
            accessory: 176,
        },
    ]
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// 외부 크레이트 없이 JSON을 만든다. `debug`는 사람이 읽는 설명용이다.
fn render() -> String {
    let mut out = String::from("{\n  \"client\": [\n");
    let client: Vec<String> = client_samples()
        .iter()
        .map(|m| {
            format!(
                "    {{ \"hex\": \"{}\", \"debug\": \"{}\" }}",
                hex(&encode_client(m)),
                escape(&format!("{m:?}"))
            )
        })
        .collect();
    out.push_str(&client.join(",\n"));
    out.push_str("\n  ],\n  \"server\": [\n");
    let server: Vec<String> = server_samples()
        .iter()
        .map(|m| {
            let mut buf = Vec::new();
            m.put(&mut buf);
            format!(
                "    {{ \"hex\": \"{}\", \"debug\": \"{}\" }}",
                hex(&buf),
                escape(&format!("{m:?}"))
            )
        })
        .collect();
    out.push_str(&server.join(",\n"));
    out.push_str("\n  ]\n}\n");
    out
}

#[test]
fn golden_vectors_are_current() {
    let rendered = render();
    if std::env::var_os("UPDATE_VECTORS").is_some() {
        std::fs::write(PATH, &rendered).unwrap();
    }
    let saved = std::fs::read_to_string(PATH).expect("run with UPDATE_VECTORS=1 first");
    assert_eq!(saved, rendered);
}

#[test]
fn every_message_round_trips() {
    for msg in client_samples() {
        assert_eq!(decode_client(&encode_client(&msg)), Ok(msg));
    }
    let mut frame = begin_frame(42);
    assert!(!frame_has_content(&frame));
    for msg in server_samples() {
        msg.put(&mut frame);
    }
    assert!(frame_has_content(&frame));
    assert_eq!(decode_frame(&frame), Ok((42, server_samples())));
}

#[test]
fn truncated_input_is_an_error_not_a_panic() {
    for msg in client_samples() {
        let bytes = encode_client(&msg);
        for len in 0..bytes.len() {
            assert!(
                decode_client(&bytes[..len]).is_err(),
                "{msg:?} cut at {len}"
            );
        }
    }
}

#[test]
fn rejects_garbage() {
    assert_eq!(
        decode_client(&[0xFF]),
        Err(DecodeError::UnknownOpcode(0xFF))
    );
    let mut bytes = encode_client(&ClientMsg::Attack { target: 1 });
    bytes.push(0);
    assert_eq!(decode_client(&bytes), Err(DecodeError::TrailingBytes));
    assert_eq!(
        decode_client(&[0x03, 1, 0, 0xFF]),
        Err(DecodeError::InvalidUtf8)
    );
}

#[test]
fn one_move_is_seven_bytes() {
    let mut out = Vec::new();
    Move {
        id: 1,
        x: 1,
        y: 1,
        dir: 1,
    }
    .put(&mut out);
    assert_eq!(out.len(), 7);
}
