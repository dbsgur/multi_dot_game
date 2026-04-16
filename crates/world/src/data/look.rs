use protocol::look::PARTS;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::{ensure, read};

/// 고를 수 있는 겉모습. 부분마다 몇 가지인지만 안다. 어떻게 생겼는지는 화면이 정한다.
pub(crate) struct Looks {
    /// `protocol::look::PARTS`의 차례로, 부분마다 고를 수 있는 가짓수.
    counts: [usize; PARTS.len()],
}

impl Looks {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            races: Vec<IgnoredAny>,
            sexes: Vec<IgnoredAny>,
            hairs: Vec<IgnoredAny>,
            hair_colors: Vec<IgnoredAny>,
            outfits: Vec<IgnoredAny>,
            outfit_colors: Vec<IgnoredAny>,
        }
        let file: File = read("looks", text)?;
        let lists = [
            file.races,
            file.sexes,
            file.hairs,
            file.hair_colors,
            file.outfits,
            file.outfit_colors,
        ];
        let counts = lists.map(|list| list.len());
        for (count, part) in counts.iter().zip(PARTS) {
            ensure(*count > 0, "looks: every list needs a choice")?;
            ensure(
                *count <= part.room(),
                "looks: a list has more choices than its bits can tell apart",
            )?;
        }
        Ok(Self { counts })
    }

    /// `look`의 모든 부분이 목록 안의 번호이고 남는 비트가 비어 있는지.
    pub fn allows(&self, look: u32) -> bool {
        let known = PARTS
            .iter()
            .fold(0, |known, part| known | part.put(part.room() as u32 - 1));
        let mut parts = PARTS.iter().zip(self.counts);
        look & !known == 0 && parts.all(|(part, count)| (part.of(look) as usize) < count)
    }
}
