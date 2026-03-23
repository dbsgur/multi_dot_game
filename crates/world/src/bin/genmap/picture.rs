//! 바깥 땅의 글자 그림. 글자의 뜻은 땅마다 다르고(`Land::legend`), 빈칸은 원래 땅을 남긴다.

use crate::layout::Rect;

pub struct Picture {
    /// 가장 긴 줄에 맞춘 네모.
    pub rect: Rect,
    /// 첫 줄은 비어 있다.
    art: &'static str,
}

impl Picture {
    /// 왼쪽 위 칸의 자리와 그림.
    pub const fn new(left: i32, top: i32, art: &'static str) -> Self {
        let bytes = art.as_bytes();
        let (mut width, mut height, mut row, mut at) = (0, 0, 0, 0);
        while at < bytes.len() {
            assert!(bytes[at].is_ascii(), "pictures are drawn in ascii");
            if bytes[at] == b'\n' {
                height += 1;
                row = 0;
            } else {
                row += 1;
                if row > width {
                    width = row;
                }
            }
            at += 1;
        }
        Self {
            rect: Rect::new(left, top, left + width - 1, top + height - 1),
            art,
        }
    }

    /// 빈칸을 뺀 글자와 그 자리.
    pub fn symbols(&self) -> impl Iterator<Item = (i32, i32, char)> {
        let rows = (self.rect.top..).zip(self.art.lines().skip(1));
        rows.flat_map(|(y, row)| {
            let row = (self.rect.left..).zip(row.chars());
            row.filter(|&(_, symbol)| symbol != ' ')
                .map(move |(x, symbol)| (x, y, symbol))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_starts_below_the_empty_first_line() {
        let picture = Picture::new(-3, 7, "\nab\n\n  cd");
        assert_eq!(picture.rect, Rect::new(-3, 7, 0, 9));
        let symbols: Vec<_> = picture.symbols().collect();
        let expected = [(-3, 7, 'a'), (-2, 7, 'b'), (-1, 9, 'c'), (0, 9, 'd')];
        assert_eq!(symbols, expected);
    }
}
