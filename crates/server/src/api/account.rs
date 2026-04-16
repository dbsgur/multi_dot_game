//! 캐릭터 만들기, 가입, 로그인, 탈퇴.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use world::{CharacterSave, Look, WEAPON_KINDS};

use super::error::ApiError;
use super::{bearer, finish};
use crate::app::App;
use crate::game::Command;
use crate::limits::{Claimant, ClientKey};
use crate::moderation::ban_text;
use crate::secret::Secret;
use crate::store::{Created, NewAccount, Owner, PasswordHash, Registered, TokenHash, new_token};
use crate::text::{is_valid_nickname, looks_official};

type Body<T> = Result<Json<T>, JsonRejection>;
type Peer = ConnectInfo<SocketAddr>;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/guest", post(create_guest))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/password", post(change_password))
        .route("/withdraw", post(withdraw))
}

#[derive(Deserialize)]
struct NewCharacter {
    nickname: String,
    weapon: u8,
    /// `protocol::look`의 비트들. 없으면 기본 겉모습이다.
    #[serde(default)]
    look: u32,
}

#[derive(Deserialize)]
struct Registration {
    id: String,
    password: Secret,
    /// 새 캐릭터로 시작할 때만 있다.
    nickname: Option<String>,
    weapon: Option<u8>,
    #[serde(default)]
    look: u32,
}

#[derive(Deserialize)]
struct Credentials {
    id: String,
    password: Secret,
}

#[derive(Deserialize)]
struct PasswordChange {
    old: Secret,
    new: Secret,
}

#[derive(Deserialize)]
struct Withdrawal {
    password: Secret,
}

#[derive(Serialize)]
struct Session {
    token: String,
    name: String,
}

#[derive(Serialize)]
struct NewToken {
    token: String,
}

async fn create_guest(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): Peer,
    body: Body<NewCharacter>,
) -> Result<Json<Session>, ApiError> {
    let Json(new) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    let save = new_character(&app, new)?;
    create(&app, peer.ip().into(), save, None).await
}

/// 새 캐릭터를 만들 수 있는지 보고, 처음 상태를 돌려준다.
fn new_character(app: &App, new: NewCharacter) -> Result<CharacterSave, ApiError> {
    let NewCharacter {
        nickname,
        weapon,
        look,
    } = new;
    if !app.signups_open.load(Relaxed) {
        return Err(ApiError::SIGNUPS_CLOSED);
    }
    if !is_valid_nickname(&nickname) {
        return Err(ApiError::INVALID_NICKNAME);
    }
    if app.words.contains(&nickname) {
        return Err(ApiError::BANNED_NICKNAME);
    }
    if looks_official(&nickname) {
        return Err(ApiError::RESERVED_NICKNAME);
    }
    if !(1..=WEAPON_KINDS).contains(&weapon) {
        return Err(ApiError::INVALID_WEAPON);
    }
    let look = Look::parse(look).ok_or(ApiError::INVALID_LOOK)?;
    Ok(CharacterSave {
        look,
        ..CharacterSave::new_guest(nickname, weapon)
    })
}

/// `login`이 있으면 가입한 캐릭터로 만든다.
async fn create(
    app: &App,
    client: ClientKey,
    save: CharacterSave,
    login: Option<Credentials>,
) -> Result<Json<Session>, ApiError> {
    if !app.new_characters.take(client, Instant::now()) {
        return Err(ApiError::GUEST_LIMIT);
    }
    let created = try_create(app, client, save, login).await;
    if created.is_err() {
        app.new_characters.give_back(&client);
    }
    created.map(Json)
}

async fn try_create(
    app: &App,
    client: ClientKey,
    save: CharacterSave,
    login: Option<Credentials>,
) -> Result<Session, ApiError> {
    let account = match login {
        Some(Credentials { id, password }) => {
            // 이미 있는 이름이면 해시를 계산할 필요가 없다. 겹치지 않는 것은 저장하면서 보장한다.
            if app.store.find_name(&save.name).await?.is_some() {
                return Err(ApiError::NICKNAME_TAKEN);
            }
            Some(new_account(app, client, id, password).await?)
        }
        None => None,
    };
    let save = CharacterSave {
        guest: account.is_none(),
        ..save
    };
    let token = new_token()?;
    let hash = TokenHash::of(&token);
    match app.store.create(hash, &save, account.as_ref()).await? {
        Created::Yes => Ok(Session {
            token,
            name: save.name,
        }),
        Created::NameTaken => Err(ApiError::NICKNAME_TAKEN),
        Created::IdTaken => Err(ApiError::ID_TAKEN),
    }
}

/// 만들 수 있는 아이디인지 보고 비밀번호를 해시한다.
async fn new_account(
    app: &App,
    client: ClientKey,
    id: String,
    password: Secret,
) -> Result<NewAccount, ApiError> {
    if app.store.account(&id).await?.is_some() {
        return Err(ApiError::ID_TAKEN);
    }
    let password = app.passwords.hash(client, password).await??;
    Ok(NewAccount { id, password })
}

/// 규칙에 맞는 아이디와 비밀번호만 통과시킨다. 아이디는 소문자로 바꾼다.
fn check_login(id: &str, password: Secret) -> Result<Credentials, ApiError> {
    // `to_lowercase`는 켈빈 기호(K)처럼 영문이 아닌 글자까지 영문으로 바꾼다.
    let id = id.to_ascii_lowercase();
    let is_allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    if !(4..=16).contains(&id.len()) || !id.bytes().all(is_allowed) {
        return Err(ApiError::INVALID_ID);
    }
    check_password(&id, &password)?;
    Ok(Credentials { id, password })
}

fn check_password(id: &str, password: &Secret) -> Result<(), ApiError> {
    let password = password.expose();
    if !(8..=64).contains(&password.chars().count()) {
        return Err(ApiError::INVALID_PASSWORD);
    }
    if password.eq_ignore_ascii_case(id) {
        return Err(ApiError::SAME_AS_ID);
    }
    Ok(())
}

async fn register(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    body: Body<Registration>,
) -> Result<Json<Session>, ApiError> {
    let Json(body) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    let client = ClientKey::from(peer.ip());
    if headers.contains_key(AUTHORIZATION) {
        let (token, owner) = signed_in(&app, &headers).await?;
        let session = register_guest(app, client, token, owner, body).await?;
        return Ok(Json(session));
    }

    let (Some(nickname), Some(weapon)) = (body.nickname, body.weapon) else {
        return Err(ApiError::BAD_REQUEST);
    };
    let new = NewCharacter {
        nickname,
        weapon,
        look: body.look,
    };
    let save = new_character(&app, new)?;
    let login = check_login(&body.id, body.password)?;
    create(&app, client, save, Some(login)).await
}

/// 하던 캐릭터 그대로 가입한다. 새 가입을 닫아 두어도 된다.
async fn register_guest(
    app: Arc<App>,
    client: ClientKey,
    old: TokenHash,
    owner: Owner,
    body: Registration,
) -> Result<Session, ApiError> {
    if owner.account.is_some() {
        return Err(ApiError::ALREADY_REGISTERED);
    }
    let Credentials { id, password } = check_login(&body.id, body.password)?;
    let account = new_account(&app, client, id, password).await?;
    let Owner {
        character, name, ..
    } = owner;
    finish(async move {
        let _turn = app.turn(character).await;
        let token = new_token()?;
        let new = TokenHash::of(&token);
        match app.store.register(old, &account, new).await? {
            Registered::Yes => {}
            Registered::IdTaken => return Err(ApiError::ID_TAKEN),
            Registered::NotGuest => return Err(ApiError::SIGNED_OUT),
        }
        app.tell_game(Command::Registered { character }).await;
        app.tell_game(Command::Reissue {
            character,
            old,
            new,
        })
        .await;
        Ok(Session { token, name })
    })
    .await
}

/// 요청에 담긴 토큰과 그 주인.
async fn signed_in(app: &App, headers: &HeaderMap) -> Result<(TokenHash, Owner), ApiError> {
    let token = TokenHash::of(bearer(headers).ok_or(ApiError::SIGNED_OUT)?);
    let owner = app.store.owner(token).await?;
    Ok((token, owner.ok_or(ApiError::SIGNED_OUT)?))
}

/// 맞는지 확인한다. 틀린 횟수는 `claimant`와 주소마다 센다.
async fn check_known(
    app: &App,
    client: ClientKey,
    claimant: Claimant,
    password: Secret,
    known: Option<&PasswordHash>,
) -> Result<(), ApiError> {
    let attempt = app.logins.begin(client, claimant, Instant::now());
    let attempt = attempt.ok_or(ApiError::LOGIN_LIMIT)?;
    if !app.passwords.verify(client, password, known).await? {
        attempt.failed();
        return Err(ApiError::WRONG_LOGIN);
    }
    Ok(())
}

async fn login(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): Peer,
    body: Body<Credentials>,
) -> Result<Json<Session>, ApiError> {
    let Json(Credentials { id, password }) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    let id = id.to_ascii_lowercase();
    // PostgreSQL은 NUL이 든 글을 받지 않는다. 그런 아이디는 어차피 없다.
    let account = match id.contains('\0') {
        true => None,
        false => app.store.account(&id).await?,
    };
    let known = account.as_ref().map(|account| &account.password);
    let claimant = Claimant::Login(id);
    check_known(&app, peer.ip().into(), claimant, password, known).await?;
    let account = account.ok_or(ApiError::WRONG_LOGIN)?;
    if let Some(ban) = &account.ban {
        return Err(ApiError::banned(ban_text(ban)));
    }

    let token = new_token()?;
    let _turn = app.turn(account.character).await;
    let added = app
        .store
        .add_token(account.character, &account.password, TokenHash::of(&token))
        .await?;
    if !added {
        return Err(ApiError::WRONG_LOGIN);
    }
    Ok(Json(Session {
        token,
        name: account.name,
    }))
}

async fn logout(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<StatusCode, ApiError> {
    let token = TokenHash::of(bearer(&headers).ok_or(ApiError::SIGNED_OUT)?);
    let removed = app.store.remove_token(token).await?;
    let signed_out = removed.then_some(StatusCode::NO_CONTENT);
    signed_out.ok_or(ApiError::SIGNED_OUT)
}

async fn change_password(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    body: Body<PasswordChange>,
) -> Result<Json<NewToken>, ApiError> {
    let Json(PasswordChange { old, new }) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    let client = ClientKey::from(peer.ip());
    let (used, owner) = signed_in(&app, &headers).await?;
    let (id, known) = owner.account.ok_or(ApiError::SIGNED_OUT)?;
    check_password(&id, &new)?;
    let character = owner.character;
    let claimant = Claimant::Owner(used);
    check_known(&app, client, claimant, old, Some(&known)).await?;
    let password = app.passwords.hash(client, new).await??;

    finish(async move {
        let _turn = app.turn(character).await;
        let token = new_token()?;
        let hash = TokenHash::of(&token);
        let changed = app
            .store
            .change_password(character, &known, &password, hash)
            .await?;
        if !changed {
            return Err(ApiError::WRONG_LOGIN);
        }
        let reissue = Command::Reissue {
            character,
            old: used,
            new: hash,
        };
        app.tell_game(reissue).await;
        Ok(Json(NewToken { token }))
    })
    .await
}

async fn withdraw(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): Peer,
    headers: HeaderMap,
    body: Body<Withdrawal>,
) -> Result<StatusCode, ApiError> {
    let Json(Withdrawal { password }) = body.map_err(|_| ApiError::BAD_REQUEST)?;
    let (used, owner) = signed_in(&app, &headers).await?;
    let (_, known) = owner.account.ok_or(ApiError::SIGNED_OUT)?;
    let (character, name) = (owner.character, owner.name);
    let claimant = Claimant::Owner(used);
    check_known(&app, peer.ip().into(), claimant, password, Some(&known)).await?;

    finish(async move {
        let _turn = app.turn(character).await;
        if !app.store.withdraw(character, &known).await? {
            return Err(ApiError::WRONG_LOGIN);
        }
        app.tell_game(Command::Deleted { character, name }).await;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(result: Result<impl Sized, ApiError>) -> Option<String> {
        let error = result.err()?;
        Some(format!("{error:?}"))
    }

    #[test]
    fn ids_are_lowercase_letters_digits_and_underscores() {
        let password = || Secret::from("비밀번호1234");
        for (id, saved) in [
            ("hero", "hero"),
            ("Hero_1", "hero_1"),
            ("0123456789abcdef", "0123456789abcdef"),
        ] {
            assert_eq!(check_login(id, password()).ok().unwrap().id, saved);
        }
        for id in [
            "",
            "abc",
            "0123456789abcdefg",
            "영웅이다",
            "he ro",
            "hero!",
            // 켈빈 기호, 전각, 키릴 문자. 영문처럼 보이지만 다른 글자다.
            "\u{212A}ing",
            "ｈｅｒｏ",
            "h\u{435}ro",
            "hero\0",
        ] {
            let error = code(check_login(id, password())).unwrap();
            assert!(error.contains("invalid_id"), "{id:?} {error}");
        }
    }

    #[test]
    fn passwords_are_8_to_64_letters_and_not_the_id() {
        let check = |password: &str| code(check_login("longhero", password.into()));
        for ok in [
            "12345678",
            "비밀번호비밀번호",
            "longhero1",
            &"가".repeat(64),
        ] {
            assert_eq!(check(ok), None, "{ok}");
        }
        for bad in ["", "1234567", "비밀번호", &"a".repeat(65)] {
            assert!(check(bad).unwrap().contains("invalid_password"), "{bad}");
        }
        for same in ["longhero", "LongHero"] {
            assert!(check(same).unwrap().contains("same_as_id"));
        }
    }
}
