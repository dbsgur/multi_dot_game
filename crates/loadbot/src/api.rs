//! 서버의 HTTP API.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::{Client, RequestBuilder, Response};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::metrics::TickMetrics;

#[derive(Debug, Deserialize)]
pub struct Info {
    pub protocol: u8,
    pub map_hash: u32,
    pub wt: Option<WtInfo>,
}

#[derive(Debug, Deserialize)]
pub struct WtInfo {
    pub url: String,
    pub cert_hash: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Guest {
    token: String,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    error: String,
    message: String,
}

pub struct Api {
    http: Client,
    base: String,
    admin_token: Option<String>,
}

impl Api {
    pub fn new(base: &str, admin_token: Option<String>) -> Result<Self> {
        Ok(Self {
            // 서버는 10초 쉰 연결을 끊는다. 끊기는 순간에 다시 쓰지 않게 먼저 버린다.
            http: Client::builder()
                .timeout(Duration::from_secs(10))
                .pool_idle_timeout(Duration::from_secs(5))
                .build()?,
            base: base.trim_end_matches('/').to_owned(),
            admin_token,
        })
    }

    pub fn ws_url(&self) -> String {
        // http → ws, https → wss
        format!("{}/ws", self.base.replacen("http", "ws", 1))
    }

    pub async fn info(&self) -> Result<Info> {
        self.json(self.http.get(self.url("/api/info"))).await
    }

    pub async fn guest(&self, nickname: &str, weapon: u8, look: u32) -> Result<String> {
        let body = json!({ "nickname": nickname, "weapon": weapon, "look": look });
        let guest: Guest = self
            .json(self.http.post(self.url("/api/guest")).json(&body))
            .await?;
        Ok(guest.token)
    }

    pub async fn ticks(&self) -> Result<TickMetrics> {
        let mut request = self.http.get(self.url("/metrics"));
        if let Some(token) = &self.admin_token {
            request = request.bearer_auth(token);
        }
        TickMetrics::parse(&checked(request.send().await?).await?.text().await?)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    async fn json<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        checked(request.send().await?)
            .await?
            .json()
            .await
            .context("응답 형식이 다르다")
    }
}

async fn checked(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    match response.json::<ApiError>().await {
        Ok(e) => bail!("{} {} {}", status.as_u16(), e.error, e.message),
        Err(_) => bail!("{}", status),
    }
}

/// 원인까지 한 줄로 잇는다. 라이브러리에 따라 원인의 글을 이미 담고 있어 겹치는 것은 뺀다.
pub fn describe(error: &anyhow::Error) -> String {
    let mut out = String::new();
    for cause in error.chain() {
        let text = cause.to_string();
        if out.contains(&text) {
            continue;
        }
        if !out.is_empty() {
            out.push_str(": ");
        }
        out.push_str(&text);
    }
    out
}
