use std::fmt::Display;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Result, anyhow, bail, ensure};
use sqlx::postgres::PgConnectOptions;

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
    pub signups_open: bool,
    pub admin_token: Option<String>,
    pub max_players: u16,
    pub connections_per_ip: u32,
    pub guests_per_hour: u32,
    pub guests_per_day: u32,
    pub messages_per_sec: u32,
    pub messages_burst: u32,
}

/// 캐릭터를 저장할 곳.
#[derive(Debug, Clone)]
pub enum StoreConfig {
    Memory,
    Postgres(Box<PgConnectOptions>),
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

        let max_players = vars.parse("MAX_PLAYERS", 1200)?;
        ensure!(
            (1..=MAX_PLAYERS_LIMIT).contains(&max_players),
            "MAX_PLAYERS는 1~{MAX_PLAYERS_LIMIT}이어야 합니다"
        );

        Ok(Self {
            store,
            http_addr: vars.parse("HTTP_ADDR", SocketAddr::from(([127, 0, 0, 1], 8090)))?,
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
            admin_token: vars.text("ADMIN_TOKEN"),
            max_players,
            connections_per_ip: vars.parse("MAX_CONNECTIONS_PER_IP", 10)?,
            guests_per_hour: vars.parse("GUESTS_PER_IP_HOUR", 10)?,
            guests_per_day: vars.parse("GUESTS_PER_IP_DAY", 30)?,
            messages_per_sec: vars.parse("MESSAGES_PER_SEC", 20)?,
            messages_burst: vars.parse("MESSAGES_BURST", 40)?,
        })
    }

    pub fn allows_origin(&self, origin: Option<&str>) -> bool {
        match origin {
            Some(origin) => self.allowed_origins.iter().any(|allowed| allowed == origin),
            None => self.allow_missing_origin,
        }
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
        assert_eq!(config.admin_token, None);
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
}
