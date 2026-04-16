use std::borrow::Cow;

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::moderation::Refusal;
use crate::password::Busy;

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    /// 그대로 화면에 보여 줄 수 있는 문장.
    message: Cow<'static, str>,
}

impl ApiError {
    pub const NOT_FOUND: Self = Self::new(StatusCode::NOT_FOUND, "not_found", "없는 주소입니다.");
    pub const BAD_REQUEST: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "bad_request",
        "요청 형식이 올바르지 않습니다.",
    );
    pub const TIMEOUT: Self = Self::new(
        StatusCode::REQUEST_TIMEOUT,
        "timeout",
        "요청이 너무 오래 걸려 끊었습니다.",
    );
    pub const SIGNUPS_CLOSED: Self = Self::new(
        StatusCode::FORBIDDEN,
        "signups_closed",
        "지금은 새 캐릭터를 만들 수 없습니다.",
    );
    pub const INVALID_NICKNAME: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_nickname",
        "닉네임은 한글, 영문, 숫자로 2~8자여야 합니다.",
    );
    pub const BANNED_NICKNAME: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "banned_nickname",
        "쓸 수 없는 말이 들어 있는 닉네임입니다.",
    );
    pub const RESERVED_NICKNAME: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "reserved_nickname",
        "운영자로 오해할 수 있는 닉네임입니다. 다른 닉네임을 써 주세요.",
    );
    pub const NICKNAME_TAKEN: Self = Self::new(
        StatusCode::CONFLICT,
        "nickname_taken",
        "이미 쓰고 있는 닉네임입니다.",
    );
    pub const INVALID_WEAPON: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_weapon",
        "없는 무기입니다.",
    );
    pub const INVALID_LOOK: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_look",
        "고를 수 없는 겉모습입니다.",
    );
    pub const GUEST_LIMIT: Self = Self::new(
        StatusCode::TOO_MANY_REQUESTS,
        "guest_limit",
        "캐릭터를 너무 많이 만들었습니다. 나중에 다시 시도해 주세요.",
    );
    pub const INVALID_ID: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_id",
        "아이디는 영문 소문자, 숫자, _로 4~16자여야 합니다.",
    );
    pub const ID_TAKEN: Self = Self::new(
        StatusCode::CONFLICT,
        "id_taken",
        "이미 쓰고 있는 아이디입니다.",
    );
    pub const INVALID_PASSWORD: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "invalid_password",
        "비밀번호는 8~64자여야 합니다.",
    );
    pub const SAME_AS_ID: Self = Self::new(
        StatusCode::BAD_REQUEST,
        "same_as_id",
        "비밀번호는 아이디와 달라야 합니다.",
    );
    pub const ALREADY_REGISTERED: Self = Self::new(
        StatusCode::CONFLICT,
        "already_registered",
        "이미 가입한 캐릭터입니다.",
    );
    pub const WRONG_LOGIN: Self = Self::new(
        StatusCode::UNAUTHORIZED,
        "wrong_login",
        "아이디나 비밀번호가 맞지 않습니다.",
    );
    pub const LOGIN_LIMIT: Self = Self::new(
        StatusCode::TOO_MANY_REQUESTS,
        "login_limit",
        "비밀번호를 여러 번 틀렸습니다. 15분 뒤 다시 시도해 주세요.",
    );
    pub const BUSY: Self = Self::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "busy",
        "지금 요청이 몰려 있습니다. 잠시 뒤 다시 시도해 주세요.",
    );
    pub const CONNECTION_LIMIT: Self = Self::new(
        StatusCode::TOO_MANY_REQUESTS,
        "connection_limit",
        "같은 곳에서 너무 많이 접속했습니다.",
    );
    pub const FORBIDDEN_ORIGIN: Self = Self::new(
        StatusCode::FORBIDDEN,
        "forbidden_origin",
        "허용되지 않은 웹 페이지입니다.",
    );
    pub const UNAUTHORIZED: Self =
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", "권한이 없습니다.");
    /// 토큰이 없거나 무효가 되었다.
    pub const SIGNED_OUT: Self = Self::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "로그인이 풀렸습니다. 다시 로그인해 주세요.",
    );
    const INTERNAL: Self = Self::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "서버에 문제가 생겼습니다. 잠시 뒤 다시 시도해 주세요.",
    );

    const fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            message: Cow::Borrowed(message),
        }
    }

    /// `text`에 남은 시간과 이유가 들어 있다.
    pub fn banned(text: String) -> Self {
        Self {
            message: text.into(),
            ..Self::new(StatusCode::FORBIDDEN, "banned", "")
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({ "error": self.code, "message": self.message });
        (self.status, Json(body)).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!(%error, "API 처리 실패");
        Self::INTERNAL
    }
}

impl From<Busy> for ApiError {
    fn from(_: Busy) -> Self {
        Self::BUSY
    }
}

impl From<Refusal> for ApiError {
    fn from(refusal: Refusal) -> Self {
        let missing = |message| Self::new(StatusCode::NOT_FOUND, "not_found", message);
        match refusal {
            Refusal::NoSuchName => missing("없는 이름입니다."),
            Refusal::Offline => missing("접속해 있지 않습니다."),
            Refusal::NoSuchReport => missing("없거나 이미 처리한 신고입니다."),
            Refusal::Guest => Self::new(
                StatusCode::CONFLICT,
                "not_registered",
                "가입하지 않은 캐릭터입니다.",
            ),
            Refusal::Busy => Self::BUSY,
            Refusal::Failed(error) => error.into(),
        }
    }
}
