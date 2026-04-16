//! 내가 청한 겉모습과 남에게 보이는 내 장비. 겉모습은 서버와 같은 차례로 답을 셈해 온 답과 맞춘다.

use protocol::slot;
use tokio::time::Instant;

use super::{Notes, Own};
use crate::check::{Findings, Violation};
use crate::rules::Dresser;

/// 답을 기다리는, 겉모습을 바꿔 달라는 요청 하나.
#[derive(Debug, Clone, Copy)]
pub struct Wear {
    pub look: u32,
    pub sent: Instant,
}

impl Own<'_> {
    /// 캐릭터를 만들 때 `look`을 골랐다. 접속하면 그대로 알려 와야 한다.
    pub fn made_with(mut self, look: u32) -> Self {
        self.look = look;
        self
    }

    pub fn look(&self) -> u32 {
        self.look
    }

    /// 겉모습이 마지막으로 바뀐 tick. 접속한 뒤로 그대로면 `None`.
    pub fn looked(&self) -> Option<u32> {
        self.looked
    }

    /// 남들에게 보이는, 내가 낀 갑옷과 장신구의 item id. 없으면 0.
    pub fn dress(&self) -> (u8, u8) {
        self.dress
    }

    /// 낀 갑옷이나 장신구가 마지막으로 바뀐 tick. 접속한 뒤로 그대로면 `None`.
    pub fn dressed(&self) -> Option<u32> {
        self.dressed
    }

    /// 가방으로 아는, 지금 낀 갑옷과 장신구.
    pub(super) fn worn(&self) -> (u8, u8) {
        let worn = |slot: u8| self.gear.in_slot(slot).map_or(0, |stack| stack.item);
        (worn(slot::ARMOR), worn(slot::ACCESSORY))
    }

    /// 낀 갑옷이나 장신구가 달라지면, 그때만, 이 프레임에 알려 온다. 마지막 것이 가방과 같다.
    pub(super) fn follow_dress(&mut self, tick: u32, told: &[(u8, u8)], out: &mut Findings) {
        let (before, now) = (self.dress, self.worn());
        let mut shown = before;
        let each_new = told.iter().all(|&dress| {
            let new = dress != shown;
            shown = dress;
            new
        });
        out.check(each_new && shown == now, Violation::WrongDress, || {
            format!("tick {tick}, {before:?}를 끼고 있다가 {now:?}가 됐는데 들은 것 {told:?}")
        });
        if now != before {
            (self.dress, self.dressed) = (now, Some(tick));
        }
    }

    /// `look`으로 바꿔 달라고 한다. 죽은 사람의 요청에는 답이 오지 않는다.
    pub(super) fn ask_look(&mut self, look: u32) {
        if !self.dead {
            self.wears.push_back(Wear {
                look,
                sent: Instant::now(),
            });
        }
    }

    /// 접속하며 들은 겉모습은 만들 때 고른 것이다.
    pub(super) fn start_look(&mut self, look: u32, out: &mut Findings) {
        let made = std::mem::replace(&mut self.look, look);
        out.check(
            look == made && self.rules.looks.allows(look),
            Violation::BadLook,
            || format!("{made:#x}로 만들었는데 접속하니 {look:#x}"),
        );
        self.looked = None;
        self.wears.clear();
    }

    /// 이 프레임의 답을 보낸 순서대로 요청과 짝짓는다. 바뀌면 같은 값으로 알려 오고,
    /// 이미 그 모습이면 아무 답도 없다.
    pub(super) fn answer_looks(&mut self, tick: u32, notes: &mut Notes, out: &mut Findings) {
        while let Some(&Wear { look, .. }) = self.wears.front() {
            let me = Dresser {
                look: self.look,
                last: self.looked,
            };
            match me.wear(&self.rules.looks, look, tick) {
                Ok(true) => {
                    let Some(at) = notes.looks.iter().position(|&told| told == look) else {
                        break;
                    };
                    notes.looks.remove(at);
                    (self.look, self.looked) = (look, Some(tick));
                }
                Ok(false) => {}
                Err(expected) => {
                    let mut rejects = notes.rejects.iter();
                    let Some(at) = rejects.position(|&code| code == expected) else {
                        break;
                    };
                    notes.rejects.remove(at);
                }
            }
            self.wears.pop_front();
        }
        for look in notes.looks.drain(..) {
            let before = std::mem::replace(&mut self.look, look);
            let (last, waiting) = (self.looked.replace(tick), &self.wears);
            out.add(
                Violation::BadLook,
                format!(
                    "tick {tick}, {last:?}에 바뀐 {before:#x}에서 {look:#x}로 바뀜, \
                     기다리는 요청 {waiting:?}"
                ),
            );
        }
    }
}
