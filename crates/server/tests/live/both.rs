//! 같은 시나리오를 두 저장소에서 돌린다. 개발과 화면 테스트에 쓰는 메모리 저장소가 진짜와 달라지지 않게 한다.

use server::{Config, Server};

use crate::client::{config, config_on};
use crate::database::Database;

/// 서버를 띄울 곳. 데이터베이스는 시나리오가 끝나면 지워진다.
pub struct Place {
    pub config: Config,
    _db: Option<Database>,
}

impl Place {
    pub fn memory() -> Self {
        Self {
            config: config(),
            _db: None,
        }
    }

    pub async fn postgres() -> Self {
        let db = Database::new().await;
        Self {
            config: config_on(&db.options()),
            _db: Some(db),
        }
    }

    pub async fn open(&self) -> Server {
        Server::start(self.config.clone()).await.unwrap()
    }
}

macro_rules! on_both_stores {
    ($($name:ident),* $(,)?) => {$(
        mod $name {
            use crate::both::Place;

            #[tokio::test(flavor = "multi_thread")]
            async fn memory() {
                super::$name(Place::memory()).await;
            }

            #[tokio::test(flavor = "multi_thread")]
            #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
            async fn postgres() {
                super::$name(Place::postgres().await).await;
            }
        }
    )*};
}
