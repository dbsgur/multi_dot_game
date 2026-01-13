use std::ops::Range;

use unicode_normalization::UnicodeNormalization;

const LIST: &str = include_str!("../data/banned_words.txt");

/// 금칙어 찾기. 대소문자와, 글자 사이에 끼워 넣은 띄어쓰기·기호를 무시한다.
pub struct WordFilter {
    banned: Vec<Vec<char>>,
    allowed: Vec<Vec<char>>,
}

impl Default for WordFilter {
    /// `data/banned_words.txt`의 목록.
    fn default() -> Self {
        Self::parse(LIST)
    }
}

impl WordFilter {
    fn parse(list: &str) -> Self {
        let mut filter = Self {
            banned: Vec::new(),
            allowed: Vec::new(),
        };
        for line in list.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.strip_prefix('!') {
                Some(word) => filter.allowed.push(word.chars().map(fold).collect()),
                None => filter.banned.push(line.chars().map(fold).collect()),
            }
        }
        filter
    }

    pub fn contains(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        !self.find(&chars).is_empty()
    }

    /// 금칙어를 글자 수만큼 `*`로 바꾼다.
    pub fn mask(&self, text: &str) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        for range in self.find(&chars) {
            for c in &mut chars[range] {
                if !c.is_whitespace() {
                    *c = '*';
                }
            }
        }
        chars.into_iter().collect()
    }

    fn find(&self, chars: &[char]) -> Vec<Range<usize>> {
        let (letters, origin): (Vec<char>, Vec<usize>) = chars
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_alphanumeric())
            .map(|(i, &c)| (fold(c), i))
            .unzip();

        let mut found = Vec::new();
        for start in 0..letters.len() {
            for word in &self.banned {
                if !letters[start..].starts_with(word) {
                    continue;
                }
                let end = start + word.len();
                let range = origin[start]..origin[end - 1] + 1;
                // 사이에 뭔가 끼어 있으면 앞뒤가 단어 경계일 때만 금칙어로 본다.
                // "다시 발표"까지 가리지 않기 위해서다.
                let split = range.len() > word.len();
                if split && !(is_edge(chars, range.start) && is_edge(chars, range.end)) {
                    continue;
                }
                if !self.is_allowed(&letters, &origin, start..end) {
                    found.push(range);
                }
            }
        }
        found
    }

    /// 괜찮은 말은 원문에서 붙여 썼을 때만 인정한다.
    /// 띄어 쓴 것까지 이어 붙이면 욕설 뒤에 온 다른 단어가 욕설을 숨겨 준다.
    fn is_allowed(&self, letters: &[char], origin: &[usize], hit: Range<usize>) -> bool {
        self.allowed.iter().any(|word| {
            (0..=hit.start).rev().take(word.len()).any(|at| {
                let end = at + word.len();
                end >= hit.end
                    && letters[at..].starts_with(word)
                    && origin[end - 1] - origin[at] == word.len() - 1
            })
        })
    }
}

/// `at` 바로 앞과 바로 뒤가 이어진 한 단어가 아닌지.
fn is_edge(chars: &[char], at: usize) -> bool {
    at == 0 || at == chars.len() || !chars[at - 1].is_alphanumeric() || !chars[at].is_alphanumeric()
}

/// 대소문자, 전각과 반각처럼 모양만 다른 글자를 하나로 맞춘다.
fn fold(c: char) -> char {
    let c = std::iter::once(c).nfkc().next().unwrap_or(c);
    c.to_lowercase().next().unwrap_or(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter() -> WordFilter {
        WordFilter::parse("# 설명\n나쁜말\n욕설\nBad\n!욕설금지\n")
    }

    #[test]
    fn masks_letter_for_letter() {
        let f = filter();
        assert_eq!(f.mask("이런 나쁜말을 하다니"), "이런 ***을 하다니");
        assert_eq!(f.mask("bAd BAD"), "*** ***");
        assert_eq!(f.mask("좋은말"), "좋은말");
        assert_eq!(f.mask(""), "");
    }

    #[test]
    fn sees_through_spaces_and_symbols() {
        let f = filter();
        assert_eq!(f.mask("나 쁜 말"), "* * *");
        assert_eq!(f.mask("야 나.쁜~말!"), "야 *****!");
        assert_eq!(f.mask("b-a-d"), "*****");
    }

    #[test]
    fn does_not_join_letters_of_unrelated_words() {
        let f = filter();
        assert_eq!(f.mask("하나 쁜 말"), "하나 쁜 말");
        assert_eq!(f.mask("나 쁜 말투"), "나 쁜 말투");
    }

    #[test]
    fn allowed_words_win() {
        let f = filter();
        assert!(!f.contains("욕설금지 구역"));
        assert!(f.contains("욕설 하지마"));
        assert!(f.contains("욕설금지 욕설"));
        assert!(f.contains("욕설 금지"), "띄어 쓰면 다른 말이다");
    }

    #[test]
    fn width_and_case_do_not_matter() {
        let f = filter();
        assert_eq!(f.mask("ｂＡｄ"), "***");
        assert_eq!(WordFilter::default().mask("ㅅㅂ ﾡ"), "** ﾡ");
    }

    #[test]
    fn a_swear_word_is_not_excused_by_the_next_word() {
        let f = WordFilter::default();
        for (text, masked) in [
            ("시발 점심 뭐 먹냐", "** 점심 뭐 먹냐"),
            ("시발 역시 또 죽었네", "** 역시 또 죽었네"),
            ("병신년아 꺼져", "**년아 꺼져"),
            ("나도시발 힘들다", "나도** 힘들다"),
        ] {
            assert_eq!(f.mask(text), masked);
        }
    }

    #[test]
    fn shipped_list_does_not_hit_everyday_words() {
        let f = WordFilter::default();
        assert!(!f.banned.is_empty());
        for text in [
            "다시 발표할게요",
            "여기가 시발점이야",
            "시발역 가자",
            "즉시발동 스킬이에요",
            "동시발사 하자",
            "다시발견했어",
            "도시발전",
            "질병신고 어디서 해요",
            "안녕하세요",
            "hello",
        ] {
            assert_eq!(f.mask(text), text);
        }
        assert!(
            f.banned
                .iter()
                .all(|w| w.iter().all(|c| c.is_alphanumeric()))
        );
    }
}
