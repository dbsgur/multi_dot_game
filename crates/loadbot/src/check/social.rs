//! 차단 목록과 차단한 사람의 말.

use protocol::channel;
use tokio::time::Instant;

use super::{Findings, Violation};

#[derive(Debug)]
struct Request {
    name: String,
    on: bool,
    sent: Instant,
}

#[derive(Default)]
pub struct Blocks {
    names: Vec<String>,
    /// 답을 기다리는 요청 하나.
    asked: Option<Request>,
}

impl Blocks {
    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.iter().any(|own| is_same(own, name))
    }

    pub fn asked(&mut self, name: &str, on: bool) {
        self.asked = Some(Request {
            name: name.to_owned(),
            on,
            sent: Instant::now(),
        });
    }

    /// 답을 기다리는 요청을 보낸 때.
    pub fn waiting_since(&self) -> Option<Instant> {
        self.asked.as_ref().map(|request| request.sent)
    }

    pub fn forget_request(&mut self) {
        self.asked = None;
    }

    /// 접속하자마자 받은 목록.
    pub fn start(&mut self, names: &[String]) {
        self.names = names.to_vec();
    }

    /// 새 목록이 요청한 것만큼만 달라졌는지 본다.
    pub fn told(&mut self, tick: u32, names: &[String], out: &mut Findings) {
        let mut expected = self.names.clone();
        let asked = self.asked.take();
        if let Some(Request { name, on, .. }) = &asked {
            expected.retain(|own| !is_same(own, name));
            if *on {
                expected.push(name.clone());
            }
        }
        let same = expected.len() == names.len()
            && expected
                .iter()
                .all(|name| names.iter().any(|told| is_same(told, name)));
        out.check(asked.is_some() && same, Violation::WrongBlocks, || {
            format!(
                "tick {tick}, {:?} 다음에 {names:?}, 요청 {asked:?}",
                self.names
            )
        });
        self.names = names.to_vec();
    }

    pub fn chat(&self, tick: u32, channel: u8, name: &str, out: &mut Findings) {
        out.check(
            channel != channel::SAY || !self.has(name),
            Violation::BlockedChat,
            || format!("tick {tick}, {name}"),
        );
    }
}

/// 이름은 대소문자를 가리지 않는다.
fn is_same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn words_of_the_blocked_never_arrive() {
        let mut out = Findings::default();
        let mut blocks = Blocks::default();
        blocks.start(&names(&["봇a"]));
        blocks.chat(1, channel::SAY, "봇b", &mut out);
        blocks.chat(1, channel::NOTICE, "봇a", &mut out);
        assert_eq!(out.kinds(), []);
        blocks.chat(1, channel::SAY, "봇A", &mut out);
        assert_eq!(out.kinds(), [Violation::BlockedChat]);
    }

    #[test]
    fn the_list_changes_only_as_asked() {
        let mut out = Findings::default();
        let mut blocks = Blocks::default();
        blocks.asked("봇a", true);
        blocks.told(1, &names(&["봇a"]), &mut out);
        blocks.asked("봇b", true);
        blocks.told(2, &names(&["봇a", "봇b"]), &mut out);
        blocks.asked("봇A", false);
        blocks.told(3, &names(&["봇b"]), &mut out);
        assert_eq!(out.kinds(), []);
        blocks.told(4, &names(&[]), &mut out);
        blocks.asked("봇c", true);
        blocks.told(5, &names(&["봇d"]), &mut out);
        assert_eq!(out.kinds(), [Violation::WrongBlocks; 2]);
    }
}
