//! 테스트마다 따로 쓰는 진짜 PostgreSQL 데이터베이스.
//!
//! `TEST_DATABASE_URL`이 있을 때만 돌고, 그 사용자는 데이터베이스를 만들 수 있어야 한다.
//! `TEST_DATABASE_URL=postgres://mdg:mdg@127.0.0.1:5433/mdg cargo test -p server`

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, ConnectOptions, Connection, Executor, PgConnection};

/// 버릴 때 데이터베이스도 지운다.
pub struct Database {
    server: PgConnectOptions,
    name: String,
}

impl Database {
    pub async fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let server = std::env::var("TEST_DATABASE_URL")
            .expect("TEST_DATABASE_URL이 없습니다")
            .parse()
            .unwrap();
        let id = (std::process::id(), NEXT.fetch_add(1, Relaxed));
        let name = format!("mdg_test_{}_{}", id.0, id.1);
        run(&server, format!("CREATE DATABASE {name}")).await;
        Self { server, name }
    }

    pub fn options(&self) -> PgConnectOptions {
        self.server.clone().database(&self.name)
    }

    pub async fn connect(&self) -> PgConnection {
        self.options().connect().await.unwrap()
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        let server = self.server.clone();
        let sql = format!("DROP DATABASE {} WITH (FORCE)", self.name);
        // 테스트의 런타임 안에서는 기다릴 수 없다.
        let dropped = std::thread::spawn(move || {
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(run(&server, sql));
        });
        _ = dropped.join();
    }
}

async fn run(server: &PgConnectOptions, sql: String) {
    let mut conn = server.connect().await.unwrap();
    conn.execute(AssertSqlSafe(sql)).await.unwrap();
    conn.close().await.unwrap();
}
