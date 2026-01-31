use protocol::MAX_CHAT_CHARS;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// 한 글자에 붙일 수 있는 기호 수. 실제로 쓰이는 글자는 많아야 셋이다(힌디어 "ज़िं").
const MAX_MARKS: usize = 3;

/// 보이지 않는 문자를 빼고 길이를 맞춘다. 남는 것이 없으면 `None`.
pub(super) fn clean(text: &str) -> Option<String> {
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
}
