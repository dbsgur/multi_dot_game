mod text;

use std::collections::{HashMap, VecDeque};

use protocol::{ServerMsg, Wire, channel, reject};

use crate::TICKS_PER_SEC;
use crate::entry::name_key;
use crate::world::World;

const LIMIT: usize = 5;
const LIMIT_TICKS: u32 = 10 * TICKS_PER_SEC;
/// 신고에 함께 남길 최근 말의 수.
const LOG_LINES: usize = 10;
/// 나간 사람의 말을 이만큼 더 기억한다. 말하고 바로 나가도 신고할 수 있다.
const LOG_TICKS: u32 = 10 * 60 * TICKS_PER_SEC;
const MAX_BLOCKED: usize = 100;
/// 이보다 긴 이름은 없다.
const MAX_NAME_CHARS: usize = 20;
/// 운영자의 공지에 말한 사람 대신 적는 이름.
const NOTICE_NAME: &str = "공지";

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

/// 차단한 사람들. 말만 막고 버프와 치유는 그대로 받는다.
pub(crate) struct Blocklist {
    /// (비교할 때 쓰는 이름, 보여 줄 이름)
    people: Vec<(String, String)>,
}

impl Blocklist {
    pub fn restore(names: Vec<String>) -> Self {
        let mut list = Self { people: Vec::new() };
        for name in names.into_iter().take(MAX_BLOCKED) {
            let key = name_key(&name);
            if !list.has(&key) {
                list.people.push((key, name));
            }
        }
        list
    }

    fn has(&self, key: &str) -> bool {
        self.people.iter().any(|(own, _)| own == key)
    }

    pub fn names(&self) -> Vec<String> {
        self.people.iter().map(|(_, name)| name.clone()).collect()
    }

    pub fn msg(&self) -> ServerMsg {
        ServerMsg::Blocked {
            names: self.names(),
        }
    }
}

/// 사람마다 최근에 한 말. 신고를 처리하는 사람이 보므로 금칙어를 가리지 않는다.
#[derive(Default)]
pub(crate) struct TalkLogs {
    by_name: HashMap<String, TalkLog>,
}

#[derive(Default)]
struct TalkLog {
    lines: VecDeque<String>,
    /// 접속해 있으면 `None`.
    left_at: Option<u32>,
}

impl TalkLogs {
    fn add(&mut self, name: &str, line: String) {
        let log = self.by_name.entry(name_key(name)).or_default();
        if log.lines.len() == LOG_LINES {
            log.lines.pop_front();
        }
        log.lines.push_back(line);
    }

    /// 오래전에 나간 사람의 말을 잊는다.
    pub fn forget_old(&mut self, now: u32) {
        self.by_name
            .retain(|_, log| log.left_at.is_none_or(|at| now - at < LOG_TICKS));
    }
}

impl World {
    /// 지금 말한 사람을 보고 있는 사람들과 본인에게 보낸다.
    pub(crate) fn say(&mut self, slot: u16, text: &str) {
        let Some(text) = text::clean(text) else {
            return;
        };
        let now = self.tick;
        let player = self.player_mut(slot);
        if now < player.muted_until {
            let minutes = (player.muted_until - now).div_ceil(60 * TICKS_PER_SEC);
            let text = format!("{minutes}분 뒤에 말할 수 있습니다");
            player.send(&from_nobody(channel::SYSTEM, "", &text));
            return self.refuse(slot, reject::MUTED);
        }
        if !player.chat.allow(now) {
            return self.refuse(slot, reject::CHAT_LIMIT);
        }

        let (id, name) = (player.id, player.name.clone());
        let mut line = Vec::new();
        ServerMsg::Chat {
            channel: channel::SAY,
            id,
            name: name.clone(),
            text: self.words.mask(&text),
        }
        .put(&mut line);
        self.talks.add(&name, text);
        self.player_mut(slot).out.extend_from_slice(&line);
        let speaker = name_key(&name);
        for viewer in self.views.viewers(slot) {
            if let Some(player) = &mut self.players[usize::from(viewer)]
                && !player.blocked.has(&speaker)
            {
                player.out.extend_from_slice(&line);
            }
        }
    }

    /// 차단하거나 푼다. 방금 나간 사람도 차단할 수 있어야 하므로 접속해 있는지는 보지 않는다.
    pub(crate) fn block(&mut self, slot: u16, name: &str, on: bool) {
        let found = self.find(name).and_then(|id| self.name(id));
        let name = found.unwrap_or(name).to_owned();
        let key = name_key(&name);
        let player = self.player_mut(slot);
        if on == player.blocked.has(&key) {
            return;
        }
        let people = &mut player.blocked.people;
        if !on {
            people.retain(|(own, _)| *own != key);
        } else if key == name_key(&player.name) || !could_be_name(&name) {
            return self.refuse(slot, reject::NOT_FOUND);
        } else if people.len() == MAX_BLOCKED {
            return self.refuse(slot, reject::BLOCK_LIMIT);
        } else {
            people.push((key, name));
        }
        let msg = player.blocked.msg();
        player.send(&msg);
    }

    /// `ticks` 동안 말하지 못하게 한다. 0이면 푼다. 나가면 잊으므로 접속할 때마다 다시 건다.
    pub fn mute(&mut self, id: u16, ticks: u32) {
        let until = self.tick.saturating_add(ticks);
        if let Some(slot) = self.slot(id) {
            self.player_mut(slot).muted_until = until;
        }
    }

    /// 본인에게만 보이는 안내.
    pub fn tell(&mut self, id: u16, text: &str) {
        if let Some(slot) = self.slot(id) {
            self.player_mut(slot)
                .send(&from_nobody(channel::SYSTEM, "", text));
        }
    }

    /// 맵에 있는 모두에게 보이는 운영자의 공지.
    pub fn notice(&mut self, text: &str) {
        self.tell_everyone(NOTICE_NAME, text);
    }

    /// 맵에 있는 모두에게 보이는 보스 소식. 화면은 이름이 비어 있는 것으로 공지와 가려낸다.
    pub(crate) fn boss_notice(&mut self, text: &str) {
        self.tell_everyone("", text);
    }

    fn tell_everyone(&mut self, name: &str, text: &str) {
        let msg = from_nobody(channel::NOTICE, name, text);
        for player in self.players.iter_mut().flatten() {
            player.send(&msg);
        }
    }

    /// 최근에 한 말 열 줄까지, 오래된 것부터. 금칙어를 가리지 않은 그대로다.
    pub fn chat_log(&self, name: &str) -> Vec<String> {
        let log = self.talks.by_name.get(&name_key(name));
        log.map_or_else(Vec::new, |log| log.lines.iter().cloned().collect())
    }

    /// 탈퇴한 사람의 말을 잊는다. 같은 닉네임을 새로 쓰는 사람의 신고에 섞이지 않게 한다.
    pub fn forget_talk(&mut self, name: &str) {
        self.talks.by_name.remove(&name_key(name));
    }

    /// `name`이 들어왔다.
    pub(crate) fn talk_resumes(&mut self, name: &str) {
        if let Some(log) = self.talks.by_name.get_mut(&name_key(name)) {
            log.left_at = None;
        }
    }

    /// `name`이 나갔다.
    pub(crate) fn talk_pauses(&mut self, name: &str) {
        let now = self.tick;
        if let Some(log) = self.talks.by_name.get_mut(&name_key(name)) {
            log.left_at = Some(now);
        }
    }
}

/// 차단 목록에 아무 글이나 쌓지 못하게 한다. 특히 PostgreSQL은 `\0`이 든 JSON을 받지 않아서,
/// 그런 이름이 하나라도 있으면 그 캐릭터가 영영 저장되지 않는다.
fn could_be_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name.chars().all(char::is_alphanumeric)
}

fn from_nobody(channel: u8, name: &str, text: &str) -> ServerMsg {
    ServerMsg::Chat {
        channel,
        id: 0,
        name: name.to_owned(),
        text: text.to_owned(),
    }
}

#[cfg(test)]
mod tests;
