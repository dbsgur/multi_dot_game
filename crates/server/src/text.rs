//! 사람이 적은 글을 다듬고, 사람에게 보여 줄 글을 만든다.

use std::time::Duration;

use crate::store::Penalty;

/// 신고의 설명과 운영자가 적는 이유의 길이.
pub const MAX_NOTE: usize = 100;

const MINUTES_PER_HOUR: u64 = 60;
const MINUTES_PER_DAY: u64 = 24 * MINUTES_PER_HOUR;

/// 한글은 완성된 글자만 받는다.
pub fn is_valid_nickname(name: &str) -> bool {
    (2..=8).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ('가'..='힣').contains(&c))
}

/// 운영자로 오해할 수 있는지. 운영자인 척하고 비밀번호를 물어볼 수 있다.
pub fn looks_official(name: &str) -> bool {
    let name = name.to_lowercase();
    let parts = ["운영자", "운영진", "관리자", "admin"];
    parts.iter().any(|part| name.contains(part))
        || ["gm", "공지", "공지사항", "시스템"].contains(&name.as_str())
}

/// 줄바꿈과 이어진 공백을 한 칸으로 줄이고, 글자 방향을 바꾸거나 보이지 않는 문자를 뺀 뒤
/// `max`글자에서 자른다.
pub fn one_line(text: &str, max: usize) -> String {
    let visible: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| {
            !matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
        })
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let line: String = words.join(" ").chars().take(max).collect();
    line.trim_end().to_owned()
}

/// "3일 4시간", "1시간 5분"처럼. 1분이 안 되는 것은 올린다.
pub fn length_text(length: Duration) -> String {
    let minutes = length.as_secs_f64() / 60.0;
    let minutes = (minutes.ceil() as u64).max(1);
    let (days, hours) = (minutes / MINUTES_PER_DAY, minutes / MINUTES_PER_HOUR % 24);
    let parts = [(days, "일"), (hours, "시간"), (minutes % 60, "분")];
    let shown = parts.iter().filter(|(amount, _)| *amount > 0).take(2);
    let shown: Vec<String> = shown
        .map(|(amount, unit)| format!("{amount}{unit}"))
        .collect();
    shown.join(" ")
}

pub fn penalty_text(what: &str, penalty: &Penalty) -> String {
    let left = length_text(penalty.left);
    with_reason(&format!("{what} 남은 시간: {left}."), &penalty.reason)
}

/// 이유가 적혀 있으면 뒤에 붙인다.
pub fn with_reason(text: &str, reason: &str) -> String {
    match reason {
        "" => text.to_owned(),
        reason => format!("{text} 이유: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_rules() {
        for ok in ["가나", "검객1", "Hero", "가나다라마바사아", "12"] {
            assert!(is_valid_nickname(ok), "{ok}");
        }
        for bad in [
            "",
            "가",
            "가나다라마바사아자",
            "가 나",
            "ㅋㅋ",
            "가나!",
            "名前",
            "가\u{200B}나",
            "\u{1100}\u{1161}\u{1102}\u{1161}",
        ] {
            assert!(!is_valid_nickname(bad), "{bad:?}");
        }
    }

    #[test]
    fn names_that_look_like_an_operator() {
        for name in [
            "운영자",
            "공식운영자",
            "운영진1",
            "관리자",
            "admin",
            "xAdmin1",
            "GM",
            "gm",
            "공지",
            "공지사항",
            "시스템",
        ] {
            assert!(looks_official(name), "{name}");
        }
        for name in ["공지영", "gmail1", "운영", "관리", "시스템공", "Adam"] {
            assert!(!looks_official(name), "{name}");
        }
    }

    #[test]
    fn notes_become_one_visible_line() {
        for (text, line) in [
            ("  욕을\n\n했어요\t ", "욕을 했어요"),
            ("뒤집기\u{202E}\u{200B}", "뒤집기"),
            ("\0", ""),
        ] {
            assert_eq!(one_line(text, 100), line);
        }
        assert_eq!(one_line("가나 다라", 3), "가나");
    }

    #[test]
    fn lengths_are_rounded_up_to_minutes() {
        for (seconds, text) in [
            (1, "1분"),
            (61, "2분"),
            (3600, "1시간"),
            (3660, "1시간 1분"),
            (90_000, "1일 1시간"),
            (86_400, "1일"),
            (86_460, "1일 1분"),
        ] {
            assert_eq!(length_text(Duration::from_secs(seconds)), text);
        }
        let penalty = Penalty {
            left: Duration::from_secs(300),
            reason: "도배".into(),
        };
        let text = penalty_text("막았습니다.", &penalty);
        assert_eq!(text, "막았습니다. 남은 시간: 5분. 이유: 도배");
    }
}
