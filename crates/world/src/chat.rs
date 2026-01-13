use protocol::{MAX_CHAT_CHARS, ServerMsg, Wire, channel, reject};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::TICKS_PER_SEC;
use crate::world::World;

const LIMIT: usize = 5;
const LIMIT_TICKS: u32 = 10 * TICKS_PER_SEC;

/// 한 글자에 붙일 수 있는 기호 수. 실제로 쓰이는 글자는 많아야 셋이다(힌디어 "ज़िं").
const MAX_MARKS: usize = 3;

/// 최근에 말한 틱. 10초 안에 다섯 번까지만 말할 수 있다.
#[derive(Default)]
pub(crate) struct ChatLimiter {
    spoken: [Option<u32>; LIMIT],
    oldest: usize,
}

impl ChatLimiter {
    fn allow(&mut self, now: u32) -> bool {
        if self.spoken[self.oldest].is_some_and(|at| now - at < LIMIT_TICKS) {
            return false;
        }
        self.spoken[self.oldest] = Some(now);
        self.oldest = (self.oldest + 1) % LIMIT;
        true
    }
}

impl World {
    /// 지금 말한 사람을 보고 있는 사람들과 본인에게 보낸다.
    pub(crate) fn say(&mut self, slot: u16, text: &str) {
        let Some(text) = clean(text) else {
            return;
        };
        let now = self.tick;
        let text = self.words.mask(&text);
        let player = self.player_mut(slot);
        if !player.chat.allow(now) {
            player.send(&ServerMsg::Reject {
                code: reject::CHAT_LIMIT,
            });
            return;
        }

        let mut line = Vec::new();
        ServerMsg::Chat {
            channel: channel::SAY,
            id: player.id,
            name: player.name.clone(),
            text,
        }
        .put(&mut line);
        player.out.extend_from_slice(&line);
        for viewer in self.views.viewers(slot) {
            if let Some(player) = &mut self.players[usize::from(viewer)] {
                player.out.extend_from_slice(&line);
            }
        }
    }
}

/// 보이지 않는 문자를 빼고 길이를 맞춘다. 남는 것이 없으면 `None`.
fn clean(text: &str) -> Option<String> {
    let mut visible = String::with_capacity(text.len());
    let mut chars = text.chars().filter(|&c| !is_hidden(c)).peekable();
    while let Some(c) = chars.next() {
        let joins = |c: Option<char>| c.is_some_and(|c| !c.is_alphanumeric() && !c.is_whitespace());
        // 이모지를 잇는 것만 남긴다. 글자 사이에 끼우면 보이지 않게 금칙어를 쪼갤 수 있다.
        if c == ZERO_WIDTH_JOINER
            && !(joins(visible.chars().next_back()) && joins(chars.peek().copied()))
        {
            continue;
        }
        visible.push(c);
    }

    // 자모로 나뉜 한글을 합쳐야 금칙어와 비교할 수 있다. 붙일 글자가 없거나 너무 많이 붙은
    // 기호는 뺀다. 끝없이 쌓으면 다른 사람의 채팅 줄까지 덮는다.
    let mut marks = MAX_MARKS;
    let line: String = visible
        .nfc()
        .filter(|&c| {
            marks = match c {
                _ if is_combining_mark(c) => marks + 1,
                _ if c.is_whitespace() => MAX_MARKS,
                _ => 0,
            };
            !is_combining_mark(c) || marks <= MAX_MARKS
        })
        .collect();
    let line: String = line.trim().chars().take(MAX_CHAT_CHARS).collect();
    let line = line.trim_end();
    (!line.is_empty()).then(|| line.to_owned())
}

const ZERO_WIDTH_JOINER: char = '\u{200D}';

/// 줄을 바꾸거나 글자 방향을 뒤집어 다른 사람의 채팅창을 망가뜨릴 수 있는 문자와,
/// 아무것도 그려지지 않아 빈 줄을 만들거나 금칙어를 쪼갤 수 있는 문자.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{AD}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{200B}' | '\u{200C}'
            | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{2800}' | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{E0000}'..='\u{E007F}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::testing::Sim;

    /// (말한 사람, 내용)
    fn heard(sim: &mut Sim, id: u16) -> Vec<(u16, String)> {
        sim.tick(id)
            .into_iter()
            .filter_map(|msg| match msg {
                ServerMsg::Chat { id, text, .. } => Some((id, text)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn cleaning() {
        assert_eq!(
            clean("  안녕\u{0}하\n세요\u{202E} "),
            Some("안녕하세요".into())
        );
        for emoji in ["👨‍👩‍👧", "👩🏽‍⚕️", "1️⃣"] {
            assert_eq!(clean(emoji), Some(emoji.into()));
        }
        assert_eq!(clean(" \t\r\n\u{200B} "), None);
        assert_eq!(clean(&"가".repeat(300)), Some("가".repeat(100)));
    }

    #[test]
    fn invisible_text_is_not_a_line() {
        for c in "\u{3164}\u{2800}\u{115F}\u{200C}\u{200D}\u{AD}\u{61C}\u{E0020}\u{FE0F}".chars() {
            assert_eq!(clean(&format!(" {c}{c} ")), None, "{c:?}");
        }
    }

    #[test]
    fn marks_do_not_pile_up() {
        let pile = format!("a{}", "\u{301}\u{300}".repeat(50));
        assert_eq!(clean(&pile).unwrap().chars().count(), 1 + MAX_MARKS);
        for text in ["ज़िंदगी", "ที่นี่"] {
            assert_eq!(clean(text), Some(text.into()));
        }
    }

    #[test]
    fn only_people_who_see_the_speaker_hear_it() {
        let mut sim = Sim::new();
        let speaker = sim.join_at("가", 100, 100);
        let near = sim.join_at("나", 110, 100);
        let far = sim.join_at("다", 200, 200);
        for _ in 0..5 {
            sim.advance();
        }
        sim.clear();

        sim.say(speaker, "안녕");
        assert_eq!(heard(&mut sim, speaker), [(speaker, "안녕".to_owned())]);
        assert_eq!(sim.last(near).len(), 1);
        assert!(sim.last(far).is_empty());
    }

    #[test]
    fn a_crowd_member_who_does_not_see_the_speaker_does_not_hear_it() {
        let mut sim = Sim::new();
        let ids: Vec<u16> = (0..120)
            .map(|i| sim.join_at(&format!("p{i}"), 100, 100))
            .collect();
        for _ in 0..5 {
            sim.advance();
        }
        sim.clear();

        sim.say(ids[0], "안녕");
        sim.advance();
        let mut deaf = 0;
        for &id in &ids[1..] {
            let sees = sim.clients[&id].others.contains_key(&ids[0]);
            assert_eq!(sim.last(id).len(), usize::from(sees));
            deaf += usize::from(!sees);
        }
        assert!(deaf > 0);
    }

    #[test]
    fn five_lines_per_ten_seconds() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 100, 100);
        sim.tick(id);
        for _ in 0..6 {
            sim.say(id, "안녕");
        }
        sim.say(id, "   ");
        let msgs = sim.tick(id);
        assert_eq!(msgs.len(), 6);
        assert_eq!(
            msgs[5],
            ServerMsg::Reject {
                code: reject::CHAT_LIMIT
            }
        );

        for _ in 0..98 {
            sim.advance();
        }
        sim.say(id, "아직");
        assert!(heard(&mut sim, id).is_empty());
        sim.say(id, "이제");
        assert_eq!(heard(&mut sim, id), [(id, "이제".to_owned())]);
    }

    #[test]
    fn banned_words_are_masked_on_the_way_out() {
        let mut sim = Sim::new();
        let id = sim.join_at("가", 100, 100);
        sim.tick(id);
        for (said, shown) in [
            ("what the fuck", "what the ****"),
            // 화면에는 "시발놈아"로 똑같이 보이는 것들.
            ("\u{1109}\u{1175}\u{1107}\u{1161}\u{11AF}놈아", "**놈아"),
            ("시\u{200D}발놈아", "**놈아"),
            ("시\u{AD}발놈아", "**놈아"),
        ] {
            sim.say(id, said);
            assert_eq!(heard(&mut sim, id), [(id, shown.to_owned())]);
        }
    }
}
