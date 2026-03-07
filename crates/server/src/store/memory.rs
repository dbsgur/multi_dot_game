use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use world::{Boons, CharacterSave};

use super::{
    Account, CharacterId, Created, DAY, GUEST_LIFE, HOUR, LogEntry, LogLine, MAX_TOKENS,
    NewAccount, NewReport, Owner, PasswordHash, Penalty, PenaltyKind, Profile, REPORTS_PER_HOUR,
    Registered, Report, Reported, SaveRequest, Standing, TokenHash, UNUSED_GUEST_LIFE,
};

/// 개발용. 서버를 끄면 사라진다.
#[derive(Default)]
pub struct MemoryStore(Mutex<Data>);

#[derive(Default)]
struct Data {
    /// 마지막으로 만든 번호. 지운 번호를 다시 쓰지 않는다.
    last_id: CharacterId,
    characters: HashMap<CharacterId, Character>,
    names: HashMap<String, CharacterId>,
    accounts: HashMap<String, (CharacterId, PasswordHash)>,
    /// 만든 순서대로.
    tokens: Vec<(TokenHash, CharacterId)>,
    reports: Vec<FiledReport>,
    log: Vec<LogLine>,
}

struct Character {
    save: CharacterSave,
    seq: u64,
    created_at: SystemTime,
    last_seen_at: SystemTime,
    ban: Option<Sentence>,
    mute: Option<Sentence>,
}

struct Sentence {
    until: SystemTime,
    reason: String,
}

struct FiledReport {
    report: Report,
    reporter: CharacterId,
    target: CharacterId,
    closed: bool,
}

impl Character {
    fn standing(&self) -> Standing {
        Standing {
            guest: self.save.guest,
            admin: self.save.admin,
            ban: left(self.ban.as_ref()),
            mute: left(self.mute.as_ref()),
        }
    }
}

fn left(sentence: Option<&Sentence>) -> Option<Penalty> {
    let Sentence { until, reason } = sentence?;
    let left = until.duration_since(SystemTime::now()).ok()?;
    (!left.is_zero()).then(|| Penalty {
        left,
        reason: reason.clone(),
    })
}

fn age(at: SystemTime) -> Duration {
    at.elapsed().unwrap_or_default()
}

impl Data {
    fn owner(&self, token: TokenHash) -> Option<CharacterId> {
        let found = self.tokens.iter().find(|(own, _)| *own == token);
        found.map(|&(_, character)| character)
    }

    fn account_of(&self, character: CharacterId) -> Option<(&String, &PasswordHash)> {
        let mut accounts = self.accounts.iter();
        let (id, (_, password)) = accounts.find(|(_, (owner, _))| *owner == character)?;
        Some((id, password))
    }

    /// 비밀번호가 `checked` 그대로일 때만 바꿀 수 있게 돌려준다.
    fn password_of(
        &mut self,
        character: CharacterId,
        checked: &PasswordHash,
    ) -> Option<&mut PasswordHash> {
        let mut accounts = self.accounts.values_mut();
        let (_, password) = accounts.find(|(owner, _)| *owner == character)?;
        (password == checked).then_some(password)
    }

    fn delete(&mut self, character: CharacterId) {
        self.characters.remove(&character);
        self.names.retain(|_, id| *id != character);
        self.accounts.retain(|_, (owner, _)| *owner != character);
        self.drop_tokens(character);
    }

    fn drop_tokens(&mut self, character: CharacterId) {
        self.tokens.retain(|&(_, owner)| owner != character);
    }

    fn write(&mut self, entry: &LogEntry) {
        self.log.push(LogLine {
            at: SystemTime::now(),
            actor: entry.actor.clone(),
            action: entry.action.to_owned(),
            target: entry.target.clone(),
            minutes: entry.minutes,
            reason: entry.reason.clone(),
        });
    }
}

impl MemoryStore {
    fn lock(&self) -> MutexGuard<'_, Data> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn create(
        &self,
        token: TokenHash,
        save: &CharacterSave,
        account: Option<&NewAccount>,
    ) -> Created {
        let mut data = self.lock();
        let name = save.name.to_lowercase();
        if data.names.contains_key(&name) {
            return Created::NameTaken;
        }
        if account.is_some_and(|account| data.accounts.contains_key(&account.id)) {
            return Created::IdTaken;
        }
        data.last_id += 1;
        let id = data.last_id;
        let now = SystemTime::now();
        let character = Character {
            save: save.clone(),
            seq: 0,
            created_at: now,
            last_seen_at: now,
            ban: None,
            mute: None,
        };
        data.characters.insert(id, character);
        data.names.insert(name, id);
        data.tokens.push((token, id));
        if let Some(NewAccount {
            id: login,
            password,
        }) = account
        {
            data.accounts.insert(login.clone(), (id, password.clone()));
        }
        Created::Yes
    }

    pub fn find(&self, token: TokenHash) -> Option<CharacterId> {
        self.lock().owner(token)
    }

    pub fn load(&self, token: TokenHash) -> Option<(CharacterSave, Standing)> {
        let mut data = self.lock();
        let id = data.owner(token)?;
        let character = data.characters.get_mut(&id)?;
        character.last_seen_at = SystemTime::now();
        Some((character.save.clone(), character.standing()))
    }

    pub fn standing(&self, token: TokenHash) -> Option<Standing> {
        let data = self.lock();
        Some(data.characters.get(&data.owner(token)?)?.standing())
    }

    pub fn save(&self, batch: &[&SaveRequest]) {
        let mut data = self.lock();
        for request in batch {
            let Some(character) = data.characters.get_mut(&request.character) else {
                continue;
            };
            if request.seq <= character.seq {
                continue;
            }
            // 이름과 자격은 게임이 바꾸는 값이 아니다.
            character.save = CharacterSave {
                name: character.save.name.clone(),
                guest: character.save.guest,
                admin: character.save.admin,
                ..request.save.clone()
            };
            character.seq = request.seq;
            character.last_seen_at = SystemTime::now();
        }
    }

    pub fn delete_stale_guests(&self, keep: &[CharacterId]) -> u64 {
        let mut data = self.lock();
        let is_stale = |character: &Character| {
            let CharacterSave {
                level, exp, boons, ..
            } = character.save;
            let unused = level == 1 && exp == 0 && boons == Boons::default();
            let life = if unused {
                UNUSED_GUEST_LIFE
            } else {
                GUEST_LIFE
            };
            character.save.guest && age(character.last_seen_at) > life
        };
        let stale: Vec<CharacterId> = data
            .characters
            .iter()
            .filter(|(id, character)| is_stale(character) && !keep.contains(id))
            .map(|(&id, _)| id)
            .collect();
        for &id in &stale {
            data.delete(id);
        }
        stale.len() as u64
    }

    pub fn account(&self, id: &str) -> Option<Account> {
        let data = self.lock();
        let (owner, password) = data.accounts.get(id)?;
        let character = data.characters.get(owner)?;
        Some(Account {
            character: *owner,
            name: character.save.name.clone(),
            password: password.clone(),
            ban: character.standing().ban,
        })
    }

    pub fn owner(&self, token: TokenHash) -> Option<Owner> {
        let data = self.lock();
        let character = data.owner(token)?;
        let account = data.account_of(character);
        Some(Owner {
            character,
            name: data.characters.get(&character)?.save.name.clone(),
            account: account.map(|(id, password)| (id.clone(), password.clone())),
        })
    }

    pub fn register(
        &self,
        token: TokenHash,
        account: &NewAccount,
        new_token: TokenHash,
    ) -> Registered {
        let mut data = self.lock();
        let Some(id) = data.owner(token) else {
            return Registered::NotGuest;
        };
        if data.account_of(id).is_some() {
            return Registered::NotGuest;
        }
        if data.accounts.contains_key(&account.id) {
            return Registered::IdTaken;
        }
        let login = (id, account.password.clone());
        data.accounts.insert(account.id.clone(), login);
        if let Some(character) = data.characters.get_mut(&id) {
            character.save.guest = false;
        }
        data.drop_tokens(id);
        data.tokens.push((new_token, id));
        Registered::Yes
    }

    pub fn add_token(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        token: TokenHash,
    ) -> bool {
        let mut data = self.lock();
        if data.password_of(character, checked).is_none() {
            return false;
        }
        data.tokens.push((token, character));
        let owned = data.tokens.iter().filter(|(_, owner)| *owner == character);
        let mut extra = owned.count().saturating_sub(MAX_TOKENS);
        data.tokens.retain(|&(_, owner)| {
            let drop = owner == character && extra > 0;
            extra -= usize::from(drop);
            !drop
        });
        true
    }

    pub fn remove_token(&self, token: TokenHash) -> bool {
        let mut data = self.lock();
        let before = data.tokens.len();
        data.tokens.retain(|(own, _)| *own != token);
        data.tokens.len() < before
    }

    pub fn change_password(
        &self,
        character: CharacterId,
        checked: &PasswordHash,
        password: &PasswordHash,
        token: TokenHash,
    ) -> bool {
        let mut data = self.lock();
        let Some(current) = data.password_of(character, checked) else {
            return false;
        };
        *current = password.clone();
        data.drop_tokens(character);
        data.tokens.push((token, character));
        true
    }

    pub fn withdraw(&self, character: CharacterId, checked: &PasswordHash) -> bool {
        let mut data = self.lock();
        if data.password_of(character, checked).is_none() {
            return false;
        }
        data.delete(character);
        true
    }

    pub fn find_name(&self, name: &str) -> Option<(CharacterId, String)> {
        let data = self.lock();
        let id = *data.names.get(&name.to_lowercase())?;
        Some((id, data.characters.get(&id)?.save.name.clone()))
    }

    pub fn profile(&self, id: CharacterId) -> Option<Profile> {
        let data = self.lock();
        let character = data.characters.get(&id)?;
        Some(Profile {
            name: character.save.name.clone(),
            level: character.save.level,
            exp: character.save.exp,
            gold: character.save.gold,
            account: data.account_of(id).map(|(id, _)| id.clone()),
            standing: character.standing(),
            created_at: character.created_at,
            last_seen_at: character.last_seen_at,
        })
    }

    pub fn punish(&self, kind: PenaltyKind, id: CharacterId, entry: &LogEntry) -> bool {
        let mut data = self.lock();
        let Some(character) = data.characters.get_mut(&id) else {
            return false;
        };
        let length = Duration::from_secs(60 * u64::from(entry.minutes.unwrap_or(0)));
        let sentence = (!length.is_zero()).then(|| Sentence {
            until: SystemTime::now() + length,
            reason: entry.reason.clone(),
        });
        match kind {
            PenaltyKind::Ban => character.ban = sentence,
            PenaltyKind::Mute => character.mute = sentence,
        }
        data.write(entry);
        true
    }

    pub fn set_admin(&self, id: CharacterId, admin: bool, entry: &LogEntry) -> bool {
        let mut data = self.lock();
        let Some(character) = data.characters.get_mut(&id) else {
            return false;
        };
        character.save.admin = admin;
        data.write(entry);
        true
    }

    pub fn reset_password(
        &self,
        character: CharacterId,
        password: &PasswordHash,
        entry: &LogEntry,
    ) -> bool {
        let mut data = self.lock();
        let mut accounts = data.accounts.values_mut();
        let Some((_, current)) = accounts.find(|(owner, _)| *owner == character) else {
            return false;
        };
        *current = password.clone();
        data.drop_tokens(character);
        data.write(entry);
        true
    }

    pub fn report(&self, new: &NewReport) -> Reported {
        let mut data = self.lock();
        let Some(&target) = data.names.get(&new.target.to_lowercase()) else {
            return Reported::NoSuchName;
        };
        if target == new.reporter {
            return Reported::Myself;
        }
        let mine = || data.reports.iter().filter(|r| r.reporter == new.reporter);
        if mine().any(|r| r.target == target && age(r.report.at) < DAY) {
            return Reported::Again;
        }
        if mine().filter(|r| age(r.report.at) < HOUR).count() >= REPORTS_PER_HOUR {
            return Reported::TooMany;
        }
        let name = |id| {
            let character = data.characters.get(&id);
            character.map_or_else(String::new, |character| character.save.name.clone())
        };
        let report = Report {
            id: data.reports.len() as i64 + 1,
            at: SystemTime::now(),
            reporter: name(new.reporter),
            target: name(target),
            reason: new.reason,
            text: new.text.clone(),
            lines: new.lines.clone(),
        };
        data.reports.push(FiledReport {
            report,
            reporter: new.reporter,
            target,
            closed: false,
        });
        Reported::Yes
    }

    pub fn open_reports(&self, limit: u16) -> (u64, Vec<Report>) {
        let data = self.lock();
        let open = || data.reports.iter().filter(|filed| !filed.closed);
        let first = open().take(limit.into());
        (
            open().count() as u64,
            first.map(|filed| filed.report.clone()).collect(),
        )
    }

    pub fn close_report(&self, id: i64, actor: &str) -> bool {
        let mut data = self.lock();
        let mut open = data.reports.iter_mut().filter(|filed| !filed.closed);
        let Some(filed) = open.find(|filed| filed.report.id == id) else {
            return false;
        };
        filed.closed = true;
        let entry = LogEntry::report_closed(id, actor, Some(filed.report.target.clone()));
        data.write(&entry);
        true
    }

    pub fn write_log(&self, entry: &LogEntry) {
        self.lock().write(entry);
    }

    pub fn read_log(&self, limit: u16) -> Vec<LogLine> {
        let data = self.lock();
        let latest = data.log.iter().rev().take(limit.into());
        latest.cloned().collect()
    }

    /// 시간이 `by`만큼 지난 것처럼 만든다.
    #[cfg(test)]
    pub fn pass(&self, by: Duration) {
        let mut data = self.lock();
        for character in data.characters.values_mut() {
            character.last_seen_at -= by;
            let sentences = [&mut character.ban, &mut character.mute];
            for sentence in sentences.into_iter().flatten() {
                sentence.until -= by;
            }
        }
        for filed in &mut data.reports {
            filed.report.at -= by;
        }
    }
}
