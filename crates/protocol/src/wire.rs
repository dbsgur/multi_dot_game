//! 리틀 엔디언 바이너리 읽기/쓰기.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// 버퍼가 필드 길이보다 짧다.
    UnexpectedEnd,
    /// 문자열이 UTF-8이 아니다.
    InvalidUtf8,
    /// 모르는 메시지 번호.
    UnknownOpcode(u8),
    /// 메시지를 다 읽었는데 바이트가 남았다.
    TrailingBytes,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnexpectedEnd => write!(f, "unexpected end of buffer"),
            Self::InvalidUtf8 => write!(f, "invalid utf-8 string"),
            Self::UnknownOpcode(op) => write!(f, "unknown opcode {op:#04x}"),
            Self::TrailingBytes => write!(f, "trailing bytes after message"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub struct Reader<'a> {
    buf: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf }
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn remaining(&self) -> usize {
        self.buf.len()
    }

    pub fn take(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        if self.buf.len() < len {
            return Err(DecodeError::UnexpectedEnd);
        }
        let (head, tail) = self.buf.split_at(len);
        self.buf = tail;
        Ok(head)
    }
}

pub trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError>;
}

macro_rules! wire_int {
    ($($ty:ty),*) => {$(
        impl Wire for $ty {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }

            fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
                let bytes = r.take(size_of::<$ty>())?;
                Ok(<$ty>::from_le_bytes(bytes.try_into().expect("length checked")))
            }
        }
    )*};
}

wire_int!(u8, u16, i16, u32);

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(u8::get(r)? != 0)
    }
}

/// u16 바이트 길이 + UTF-8.
impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        let mut len = self.len().min(usize::from(u16::MAX));
        while !self.is_char_boundary(len) {
            len -= 1;
        }
        (len as u16).put(out);
        out.extend_from_slice(&self.as_bytes()[..len]);
    }

    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let len = usize::from(u16::get(r)?);
        let bytes = r.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| DecodeError::InvalidUtf8)
    }
}

/// u8 개수 + 원소. 255개를 넘는 목록은 보내는 쪽에서 나눠야 한다.
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        debug_assert!(self.len() <= usize::from(u8::MAX), "list too long");
        let len = self.len().min(usize::from(u8::MAX));
        out.push(len as u8);
        for item in &self[..len] {
            item.put(out);
        }
    }

    fn get(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let len = usize::from(u8::get(r)?);
        (0..len).map(|_| T::get(r)).collect()
    }
}

/// 필드를 순서대로 이어 붙이는 구조체를 정의한다.
macro_rules! wire_struct {
    ($(#[$meta:meta])* pub struct $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name { $($(#[$fmeta])* pub $field: $ty),* }

        impl $crate::wire::Wire for $name {
            fn put(&self, out: &mut Vec<u8>) {
                $($crate::wire::Wire::put(&self.$field, out);)*
            }

            fn get(r: &mut $crate::wire::Reader<'_>) -> Result<Self, $crate::wire::DecodeError> {
                Ok(Self { $($field: $crate::wire::Wire::get(r)?),* })
            }
        }
    };
}

/// 메시지 번호(u8) + 필드로 이루어진 메시지 묶음을 정의한다.
macro_rules! wire_messages {
    ($(#[$meta:meta])* pub enum $name:ident {
        $($(#[$vmeta:meta])* $op:literal => $variant:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty),* $(,)? }),* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum $name { $($(#[$vmeta])* $variant { $($(#[$fmeta])* $field: $ty),* }),* }

        impl $crate::wire::Wire for $name {
            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$variant { $($field),* } => {
                        out.push($op);
                        $($crate::wire::Wire::put($field, out);)*
                    })*
                }
            }

            fn get(r: &mut $crate::wire::Reader<'_>) -> Result<Self, $crate::wire::DecodeError> {
                match <u8 as $crate::wire::Wire>::get(r)? {
                    $($op => Ok(Self::$variant { $($field: $crate::wire::Wire::get(r)?),* }),)*
                    other => Err($crate::wire::DecodeError::UnknownOpcode(other)),
                }
            }
        }
    };
}

pub(crate) use {wire_messages, wire_struct};
