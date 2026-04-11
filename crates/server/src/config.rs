use std::fmt::{self, Display};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Result, anyhow, bail, ensure};
use sqlx::postgres::PgConnectOptions;

use crate::secret::Secret;

/// 시야 표가 인원의 제곱만큼 메모리를 쓰고, 한 스레드에서 도는 구조라 이보다 크게는 의미가 없다.
const MAX_PLAYERS_LIMIT: u16 = 5000;

#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) store: StoreConfig,
    pub http_addr: SocketAddr,
    /// `None`이면 WebTransport를 쓰지 않는다.
    pub wt_addr: Option<SocketAddr>,
    pub wt_url: Option<String>,
    pub tls: Option<TlsFiles>,
    pub allowed_origins: Vec<String>,
    pub allow_missing_origin: bool,
    /// 켤 때의 값. 켜 둔 채로 바꿀 수 있다.
    pub signups_open: bool,
    pub admin_token: Option<Secret>,
    pub max_players: u16,
    pub connections_per_ip: u32,
    pub guests_per_hour: u32,
    pub guests_per_day: u32,
    pub login_failures_per_id: u32,
    pub login_failures_per_ip: u32,
    pub messages_per_sec: u32,
    pub messages_burst: u32,
    /// 보스가 처음 나타날 때까지의 시간(초). 없으면 정해진 간격을 따른다.
    pub boss_first_seconds: Option<u32>,
}

/// 캐릭터를 저장할 곳.
#[derive(Clone)]
pub enum StoreConfig {
    Memory,
    Postgres(Box<PgConnectOptions>),
}

impl fmt::Debug for StoreConfig {
    /// 접속 주소에는 비밀번호가 들어 있다.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Memory => "Memory",
            Self::Postgres(_) => "Postgres",
        })
    }
}

#[derive(Debug, Clone)]
pub struct TlsFiles {
    pub cert: PathBuf,
    pub key: PathBuf,
    /// 파일이 바뀌었는지 확인하는 간격.
    pub check_every: Duration,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// 값은 `.env.example`에 설명되어 있다.
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let vars = Vars { get };

        let store = match (vars.flag("MEMORY_STORE", false)?, vars.text("DATABASE_URL")) {
            (true, None) => StoreConfig::Memory,
            (false, Some(url)) => {
                // sqlx는 앞부분을 확인하지 않아 `사용자:비밀번호@주소`도 엉뚱하게 읽는다.
                let is_postgres =
                    url.starts_with("postgres://") || url.starts_with("postgresql://");
                match url.parse() {
                    Ok(options) if is_postgres => StoreConfig::Postgres(Box::new(options)),
                    // 비밀번호가 들어 있으므로 값을 오류에 넣지 않는다.
                    _ => bail!(
                        "DATABASE_URL이 올바르지 않습니다. 예: postgres://사용자:비밀번호@주소:포트/DB이름"
                    ),
                }
            }
            (true, Some(_)) => {
                bail!("MEMORY_STORE=1과 DATABASE_URL 가운데 하나만 설정해야 합니다")
            }
            (false, None) => bail!(
                "저장할 곳이 없습니다. DATABASE_URL을 설정하세요. 개발 중이라면 MEMORY_STORE=1도 됩니다(서버를 끄면 캐릭터가 사라집니다)"
            ),
        };

        let wt_addr = match (vars.get)("WT_ADDR") {
            Some(value) if value.trim().is_empty() => None,
            _ => Some(vars.parse("WT_ADDR", SocketAddr::from(([127, 0, 0, 1], 4433)))?),
        };
        let wt_url = vars.text("WT_URL");
        let tls = match (vars.text("CERT_FILE"), vars.text("KEY_FILE")) {
            (Some(cert), Some(key)) => Some(TlsFiles {
                cert: cert.into(),
                key: key.into(),
                check_every: Duration::from_secs(30),
            }),
            (None, None) => None,
            _ => bail!("CERT_FILE과 KEY_FILE은 함께 설정해야 합니다"),
        };
        ensure!(
            tls.is_none() || wt_addr.is_none() || wt_url.is_some(),
            "CERT_FILE을 쓸 때는 WT_URL에 인증서 도메인으로 된 주소를 적어야 합니다"
        );

        let http_addr = vars.parse("HTTP_ADDR", SocketAddr::from(([127, 0, 0, 1], 8090)))?;
        // WebTransport는 자체 서명 인증서로도 암호화되므로 HTTP만 본다.
        ensure!(
            tls.is_some() || is_loopback(http_addr.ip()) || vars.flag("ALLOW_INSECURE", false)?,
            "CERT_FILE 없이 HTTP_ADDR={http_addr}로 열면 비밀번호가 암호화되지 않은 채 오갑니다. \
             CERT_FILE과 KEY_FILE을 설정하세요. 앞에서 TLS를 풀어 주는 서버가 있을 때만 ALLOW_INSECURE=1을 쓰세요"
        );

        let max_players = vars.parse("MAX_PLAYERS", 1200)?;
        ensure!(
            (1..=MAX_PLAYERS_LIMIT).contains(&max_players),
            "MAX_PLAYERS는 1~{MAX_PLAYERS_LIMIT}이어야 합니다"
        );

        Ok(Self {
            store,
            http_addr,
            wt_addr,
            wt_url,
            tls,
            allowed_origins: vars
                .text("ALLOWED_ORIGINS")
                .as_deref()
                .unwrap_or("http://localhost:5173,http://127.0.0.1:5173")
                .split(',')
                .map(|origin| origin.trim().trim_end_matches('/').to_owned())
                .filter(|origin| !origin.is_empty())
                .collect(),
            allow_missing_origin: vars.flag("ALLOW_MISSING_ORIGIN", true)?,
            signups_open: vars.flag("SIGNUPS_OPEN", true)?,
            admin_token: vars.text("ADMIN_TOKEN").map(Secret::from),
            max_players,
            connections_per_ip: vars.parse("MAX_CONNECTIONS_PER_IP", 10)?,
            guests_per_hour: vars.parse("GUESTS_PER_IP_HOUR", 10)?,
            guests_per_day: vars.parse("GUESTS_PER_IP_DAY", 30)?,
            login_failures_per_id: vars.parse("LOGIN_FAILURES_PER_ID", 10)?,
            login_failures_per_ip: vars.parse("LOGIN_FAILURES_PER_IP", 30)?,
            messages_per_sec: vars.parse("MESSAGES_PER_SEC", 30)?,
            messages_burst: vars.parse("MESSAGES_BURST", 60)?,
            boss_first_seconds: match vars.text("BOSS_FIRST_SECONDS") {
                Some(_) => Some(vars.parse("BOSS_FIRST_SECONDS", 0)?),
                None => None,
            },
        })
    }

    pub fn allows_origin(&self, origin: Option<&str>) -> bool {
        match origin {
            Some(origin) => self.allowed_origins.iter().any(|allowed| allowed == origin),
            None => self.allow_missing_origin,
        }
    }

    /// 이 컴퓨터에서 연 웹 페이지만 받는지. 개발할 때가 그렇고, 남에게 연 서버는
    /// 앞에 무엇을 두든 그 페이지의 주소를 허용해야 하므로 아니다.
    pub fn is_local(&self) -> bool {
        self.allowed_origins.iter().all(|origin| {
            let host = origin.split_once("://").map_or("", |(_, host)| host);
            is_local_host(host)
        })
    }

    /// 브라우저에 알려 줄 WebTransport 주소. `bound`는 실제로 열린 주소다.
    pub fn wt_url(&self, bound: SocketAddr) -> String {
        if let Some(url) = &self.wt_url {
            return url.clone();
        }
        let host = match bound.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
            ip => ip,
        };
        format!("https://{}/wt", SocketAddr::new(host, bound.port()))
    }
}

fn is_loopback(ip: IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

/// `localhost:5173`, `127.0.0.1`, `[::1]:80`처럼 이 컴퓨터를 가리키는 주소인지.
pub fn is_local_host(host: &str) -> bool {
    if let Ok(addr) = host.parse::<SocketAddr>() {
        return is_loopback(addr.ip());
    }
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.parse::<u16>().is_ok() => name,
        _ => host,
    };
    let name = name.trim_start_matches('[').trim_end_matches(']');
    name.eq_ignore_ascii_case("localhost") || name.parse().is_ok_and(is_loopback)
}

struct Vars<F> {
    get: F,
}

impl<F: Fn(&str) -> Option<String>> Vars<F> {
    /// 빈 값은 없는 것으로 본다.
    fn text(&self, name: &str) -> Option<String> {
        let value = (self.get)(name)?;
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    }

    fn parse<T: FromStr>(&self, name: &str, default: T) -> Result<T>
    where
        T::Err: Display,
    {
        match self.text(name) {
            Some(value) => value
                .parse()
                .map_err(|e| anyhow!("{name}의 값 {value:?}이 올바르지 않습니다: {e}")),
            None => Ok(default),
        }
    }

    fn flag(&self, name: &str, default: bool) -> Result<bool> {
        match self.text(name).as_deref() {
            None => Ok(default),
            Some("1" | "true") => Ok(true),
            Some("0" | "false") => Ok(false),
            Some(other) => bail!("{name}은 0 또는 1이어야 합니다({other:?})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Result<Config> {
        Config::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn a_store_must_be_chosen_explicitly() {
        const URL: &str = "postgres://mdg:secret@127.0.0.1:5433/mdg";
        let chosen = |vars: &[_]| config(vars).map(|config| config.store);
        assert!(matches!(
            chosen(&[("MEMORY_STORE", "1"), ("DATABASE_URL", " ")]),
            Ok(StoreConfig::Memory)
        ));
        for memory in ["", "0"] {
            let vars = [("MEMORY_STORE", memory), ("DATABASE_URL", URL)];
            let Ok(StoreConfig::Postgres(options)) = chosen(&vars) else {
                panic!("DATABASE_URL을 쓰지 않음");
            };
            assert_eq!(options.get_port(), 5433);
        }

        let error = |vars: &[_]| chosen(vars).unwrap_err().to_string();
        assert!(error(&[]).contains("DATABASE_URL"));
        assert!(error(&[("MEMORY_STORE", "0")]).contains("MEMORY_STORE"));
        assert!(error(&[("MEMORY_STORE", "1"), ("DATABASE_URL", URL)]).contains("하나만"));
    }

    #[test]
    fn a_wrong_database_url_does_not_show_the_password() {
        for url in ["mdg:secret@db", "postgres://mdg:secret@db:port/mdg"] {
            let error = config(&[("DATABASE_URL", url)]).unwrap_err();
            let error = format!("{error:?}");
            assert!(error.contains("DATABASE_URL") && !error.contains("secret"));
        }
    }

    #[test]
    fn defaults_are_local_only() {
        let config = config(&[("MEMORY_STORE", "1"), ("ADMIN_TOKEN", " ")]).unwrap();
        assert_eq!(config.http_addr.to_string(), "127.0.0.1:8090");
        assert_eq!(config.wt_addr.unwrap().to_string(), "127.0.0.1:4433");
        assert!(config.admin_token.is_none() && config.is_local());
        assert!(config.allows_origin(Some("http://localhost:5173")));
        assert!(!config.allows_origin(Some("https://evil.example")));
        assert!(config.allows_origin(None));
        assert_eq!(
            config.wt_url("0.0.0.0:4433".parse().unwrap()),
            "https://127.0.0.1:4433/wt"
        );
        assert_eq!(
            config.wt_url("[::1]:5".parse().unwrap()),
            "https://[::1]:5/wt"
        );
    }

    #[test]
    fn bad_values_are_reported_by_name() {
        for (name, value) in [
            ("HTTP_ADDR", "8090"),
            ("MAX_PLAYERS", "0"),
            ("MAX_PLAYERS", "60000"),
            ("SIGNUPS_OPEN", "yes"),
            ("BOSS_FIRST_SECONDS", "곧"),
            ("CERT_FILE", "cert.pem"),
        ] {
            let error = config(&[("MEMORY_STORE", "1"), (name, value)]).unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
        }
        let tls = [("MEMORY_STORE", "1"), ("CERT_FILE", "a"), ("KEY_FILE", "b")];
        assert!(config(&tls).unwrap_err().to_string().contains("WT_URL"));
    }

    #[test]
    fn an_empty_wt_addr_turns_webtransport_off() {
        let config = config(&[("MEMORY_STORE", "1"), ("WT_ADDR", "")]).unwrap();
        assert_eq!(config.wt_addr, None);
    }

    #[test]
    fn passwords_do_not_travel_unencrypted() {
        let start = |vars: &[_]| config(&[&[("MEMORY_STORE", "1")], vars].concat());
        for addr in ["0.0.0.0:80", "[::]:80", "192.168.0.2:80"] {
            let error = start(&[("HTTP_ADDR", addr)]).unwrap_err().to_string();
            assert!(error.contains("CERT_FILE") && error.contains("ALLOW_INSECURE"));
            let tls = [("CERT_FILE", "a"), ("KEY_FILE", "b"), ("WT_ADDR", "")];
            assert!(start(&[&[("HTTP_ADDR", addr)], &tls[..]].concat()).is_ok());
            assert!(start(&[("HTTP_ADDR", addr), ("ALLOW_INSECURE", "1")]).is_ok());
        }
        assert!(start(&[("HTTP_ADDR", "[::1]:80"), ("WT_ADDR", "0.0.0.0:4433")]).is_ok());
    }

    #[test]
    fn secrets_are_not_printed() {
        let vars = [
            ("DATABASE_URL", "postgres://mdg:secret@db/mdg"),
            ("ADMIN_TOKEN", "secret"),
        ];
        let printed = format!("{:?}", config(&vars).unwrap());
        assert!(!printed.contains("secret"), "{printed}");
    }

    #[test]
    fn a_server_for_other_people_is_not_local() {
        let local = |origins| {
            let vars = [("MEMORY_STORE", "1"), ("ALLOWED_ORIGINS", origins)];
            config(&vars).unwrap().is_local()
        };
        assert!(local(
            "http://localhost:5173,http://127.0.0.1,http://[::1]:5173"
        ));
        for origins in [
            "https://play.example",
            "http://localhost:5173,https://play.example",
            "http://localhost.evil.example",
            "http://127.0.0.1.evil.example",
        ] {
            assert!(!local(origins), "{origins}");
        }
    }
}
