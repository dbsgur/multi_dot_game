//! 스킬이 닿는 곳.

use super::{Aim, Shape, Skill, apart, distance};
use crate::map::{Pos, between, offset};

/// 화면 전체. 쓴 사람에게서 가로와 세로로 이만큼이다.
const SCREEN: (u8, u8) = (32, 16);
/// 방금 움직인 대상은 사거리에서 이만큼 벗어나도 된다.
const LAG: u8 = 1;

impl Skill {
    /// `from`에 선 사람이 `on`에 있는 대상을 고를 수 있는지. 나에게 쓰는 것이면 `on`이 내 자리다.
    /// `slack`은 내가 모르는 사이에 걸었을 수 있는 칸이다.
    pub fn aims_at(&self, from: Pos, on: Pos, slack: u8) -> bool {
        let far = match self.aim {
            Aim::Myself => 0,
            Aim::Enemy | Aim::Ally => self.range + LAG,
        };
        distance(from, on) <= far + slack
    }

    /// `from`에 선 사람이 `on`을 골라 썼을 때 `at`에 있는 것이 맞을 수 있는지.
    pub fn reaches(&self, from: Pos, on: Pos, at: Pos, slack: u8) -> bool {
        let within = |center, size: u8| distance(center, at) <= size + slack;
        match self.shape {
            Shape::Single | Shape::Dash => within(on, 0),
            Shape::Step | Shape::Backstep => false,
            Shape::Circle => within(on, self.size),
            Shape::Screen => is_on_screen(from, at, slack),
            // 고른 대상은 비스듬히 있거나 한 칸 벗어났어도 맞는다.
            Shape::Arc | Shape::Line => {
                let aside = match self.shape {
                    Shape::Line => slack.into(),
                    _ => i32::MAX,
                };
                within(on, 0) || within(from, self.size) && is_ahead(from, on, at, aside, slack)
            }
        }
    }
}

impl Skill {
    /// 이동 스킬로 `from`에서 `to`로 옮겨 갈 수 있는지. 네 방향 가운데 하나로 곧게 한 칸에서
    /// `size`칸까지다. 어느 쪽을 보고 있었는지와 무엇이 길을 막는지는 여기서 모른다.
    pub fn strides(&self, from: Pos, to: Pos) -> bool {
        let steps = between(from, to).count();
        self.moves() && (1..=usize::from(self.size)).contains(&steps)
    }
}

/// `from`에 선 사람의 화면 전체에 드는지.
pub fn is_on_screen(from: Pos, at: Pos, slack: u8) -> bool {
    let (dx, dy) = apart(from, at);
    dx <= SCREEN.0 + slack && dy <= SCREEN.1 + slack
}

/// 두 자리가 `off`칸까지 달라도 `from`에 선 사람의 화면 전체에 꼭 드는지.
pub fn is_surely_on_screen(from: Pos, at: Pos, off: u8) -> bool {
    let (dx, dy) = apart(from, at);
    dx <= SCREEN.0 - off && dy <= SCREEN.1 - off
}

/// `from`에서 `on`을 바라볼 때 `at`이 앞쪽이고 옆으로 `aside`칸 안인지.
/// 비스듬하면 가로와 세로 가운데 어느 쪽을 보는지 모르므로 어느 쪽이든 된다.
fn is_ahead(from: Pos, on: Pos, at: Pos, aside: i32, slack: u8) -> bool {
    let (look, it) = (offset(from, on), offset(from, at));
    let slack = i32::from(slack);
    let ahead = |look: i32, other: i32, it: i32, beside: i32| {
        // 걷는 사이에 바라보는 쪽이 달라졌을 수 있다.
        let may_face = look.abs() + 2 * slack >= other.abs();
        let front = look.abs() <= slack || it * look.signum() >= -slack;
        may_face && front && beside.abs() <= aside
    };
    ahead(look.0, look.1, it.0, it.1) || ahead(look.1, look.0, it.1, it.0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::RULES;
    use super::*;

    const ME: Pos = (100, 60);
    const RIGHT: Pos = (103, 60);

    fn hits(id: u8, on: Pos, at: Pos, slack: u8) -> bool {
        RULES.skill(id).unwrap().reaches(ME, on, at, slack)
    }

    #[test]
    fn a_skill_reaches_only_its_own_shape() {
        assert!(hits(33, (101, 60), (101, 60), 0) && !hits(33, (101, 60), (102, 60), 0));
        // 언월도 휩쓸기는 앞쪽 두 칸의 반원, 찌르기는 앞쪽 세 칸의 직선.
        assert!(hits(1, (101, 60), (102, 62), 0) && !hits(1, (101, 60), (99, 60), 0));
        assert!(hits(2, RIGHT, (102, 60), 0) && !hits(2, RIGHT, (102, 61), 0));
        assert!(!hits(2, RIGHT, (104, 60), 0));
        assert!(hits(2, (103, 62), (103, 62), 0), "고른 대상은 비스듬해도");
        assert!(hits(2, RIGHT, (102, 61), 1), "그사이 한 칸 걸었을 수 있다");
        assert!(hits(1, (101, 61), (102, 58), 0), "비스듬하면 어느 쪽이든");
        // 유성은 대상 둘레 세 칸, 천벌은 여덟 칸.
        assert!(hits(45, RIGHT, (106, 63), 0) && !hits(45, RIGHT, (107, 60), 0));
        assert!(hits(78, RIGHT, (111, 52), 0) && !hits(78, RIGHT, (112, 60), 0));
    }

    #[test]
    fn a_whole_screen_is_32_by_16_from_the_caster() {
        for id in [73, 74, 75, 76, 77, 80] {
            assert!(hits(id, ME, (132, 76), 0) && hits(id, ME, (68, 44), 0));
            assert!(!hits(id, ME, (133, 60), 0) && !hits(id, ME, (100, 77), 0));
        }
        assert!(!hits(81, ME, (109, 60), 0), "천수관음은 둘레 여덟 칸");
    }

    #[test]
    fn a_move_goes_straight_up_to_its_size_and_strikes_nobody() {
        // 질풍보는 네 칸, 점멸은 여섯 칸, 물러서기는 네 칸.
        let strides = |id: u8, to| RULES.skill(id).unwrap().strides(ME, to);
        for id in [82, 88] {
            assert!(strides(id, (101, 60)) && strides(id, (104, 60)) && strides(id, (96, 60)));
            assert!(strides(id, (100, 56)) && strides(id, (100, 64)));
            assert!(!strides(id, ME), "제자리");
            assert!(
                !strides(id, (105, 60)) && !strides(id, (100, 65)),
                "다섯 칸"
            );
            assert!(
                !strides(id, (101, 61)) && !strides(id, (103, 59)),
                "비스듬히"
            );
            assert!(!hits(id, ME, ME, 0) && !hits(id, ME, (101, 60), 3));
        }
        assert!(strides(87, (106, 60)) && !strides(87, (107, 60)));
        assert!(
            !strides(1, (101, 60)) && !strides(4, (101, 60)),
            "이동 스킬만"
        );
    }

    #[test]
    fn a_target_is_chosen_within_range_or_a_step_behind() {
        let aims = |id: u8, on| RULES.skill(id).unwrap().aims_at(ME, on, 0);
        assert!(aims(78, (106, 60)) && !aims(78, (107, 60)), "5칸과 한 칸");
        assert!(aims(73, ME) && !aims(73, (101, 60)), "나에게");
        assert!(aims(65, (94, 60)) && !aims(65, (93, 60)), "아군에게");
    }
}
