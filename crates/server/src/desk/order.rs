//! 운영자가 채팅창에 적는 `/` 명령.

#[derive(Debug, PartialEq, Eq)]
pub enum Order<'a> {
    Kick {
        name: &'a str,
        reason: String,
    },
    Ban(Sentence<'a>),
    Mute(Sentence<'a>),
    Notice(String),
    Reports,
    /// 처리한 신고의 번호.
    Close(i64),
    Help,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sentence<'a> {
    pub name: &'a str,
    /// 0이면 푼다.
    pub minutes: u32,
    pub reason: String,
}

impl Order<'_> {
    /// 이 명령으로 끊거나 막을 사람.
    pub fn target(&self) -> Option<&str> {
        match self {
            Self::Kick { name, .. } => Some(name),
            Self::Ban(sentence) | Self::Mute(sentence) => Some(sentence.name),
            Self::Notice(_) | Self::Reports | Self::Close(_) | Self::Help => None,
        }
    }
}

/// 명령, 뒤에 적을 것, 하는 일.
const USAGE: [(&str, &str, &str); 7] = [
    ("/추방", "이름 [이유]", "접속을 끊습니다"),
    (
        "/정지",
        "이름 분 [이유]",
        "그 시간 동안 접속을 막습니다. 0이면 풉니다",
    ),
    (
        "/채금",
        "이름 분 [이유]",
        "그 시간 동안 채팅을 막습니다. 0이면 풉니다",
    ),
    ("/공지", "내용", "모두에게 알립니다"),
    ("/신고", "", "처리하지 않은 신고를 봅니다"),
    ("/처리", "번호", "신고를 처리한 것으로 표시합니다"),
    ("/도움", "", "명령을 봅니다"),
];

pub fn help() -> Vec<String> {
    let lines = USAGE.iter().map(|(command, rest, what)| match *rest {
        "" => format!("{command}: {what}"),
        rest => format!("{command} {rest}: {what}"),
    });
    lines.collect()
}

/// 잘못 적었으면 쓰는 법을 돌려준다.
pub fn parse(line: &str) -> Result<Order<'_>, String> {
    let mut words = line.split_whitespace();
    let command = words.next().unwrap_or_default();
    let Some((_, rest, _)) = USAGE.iter().find(|(known, ..)| *known == command) else {
        return Err("모르는 명령입니다. /도움을 입력하면 명령을 볼 수 있습니다.".to_owned());
    };
    let order = match command {
        "/추방" => words.next().map(|name| Order::Kick {
            name,
            reason: join(words),
        }),
        "/정지" => sentence(words).map(Order::Ban),
        "/채금" => sentence(words).map(Order::Mute),
        "/공지" => Some(join(words))
            .filter(|text| !text.is_empty())
            .map(Order::Notice),
        "/신고" => Some(Order::Reports),
        "/처리" => words
            .next()
            .and_then(|id| {
                id.trim_start_matches('#')
                    .trim_end_matches('번')
                    .parse()
                    .ok()
            })
            .map(Order::Close),
        _ => Some(Order::Help),
    };
    order.ok_or_else(|| format!("이렇게 적어 주세요: {command} {rest}"))
}

fn sentence<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Sentence<'a>> {
    let name = words.next()?;
    let minutes = words.next()?.trim_end_matches('분').parse().ok()?;
    Some(Sentence {
        name,
        minutes,
        reason: join(words),
    })
}

fn join<'a>(words: impl Iterator<Item = &'a str>) -> String {
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_read_as_written() {
        let sentence = |minutes, reason: &str| Sentence {
            name: "철수",
            minutes,
            reason: reason.to_owned(),
        };
        for (line, order) in [
            (
                " /추방  철수 도배를  계속함",
                Order::Kick {
                    name: "철수",
                    reason: "도배를 계속함".into(),
                },
            ),
            ("/정지 철수 60 욕설", Order::Ban(sentence(60, "욕설"))),
            ("/정지 철수 0", Order::Ban(sentence(0, ""))),
            ("/채금 철수 10분", Order::Mute(sentence(10, ""))),
            ("/공지 곧 점검합니다", Order::Notice("곧 점검합니다".into())),
            ("/신고", Order::Reports),
            ("/처리 12", Order::Close(12)),
            ("/처리 12번", Order::Close(12)),
            ("/도움", Order::Help),
        ] {
            assert_eq!(parse(line), Ok(order), "{line}");
        }
    }

    #[test]
    fn a_mistake_is_answered_with_how_to_write_it() {
        for line in [
            "/추방",
            "/정지 철수",
            "/정지 철수 욕설",
            "/정지 철수 -1",
            "/채금",
            "/공지  ",
            "/처리",
            "/처리 하나",
        ] {
            let command = line.split(' ').next().unwrap();
            let help = parse(line).unwrap_err();
            assert!(help.contains(command) && help.contains("이렇게"), "{help}");
        }
        for line in ["/", "/없는것", "//정지 철수 1", "/정지철수 1"] {
            assert!(parse(line).unwrap_err().contains("모르는 명령"), "{line}");
        }
    }

    #[test]
    fn help_shows_every_order() {
        let help = help();
        assert_eq!(help.len(), USAGE.len());
        for (line, (command, ..)) in help.iter().zip(USAGE) {
            assert!(line.starts_with(command));
        }
    }
}
