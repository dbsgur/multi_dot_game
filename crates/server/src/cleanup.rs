use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use tokio::sync::{mpsc, oneshot};

use crate::app::App;
use crate::game::Command;
use crate::store::Store;

const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// 오래 들어오지 않은 게스트를 켤 때 한 번, 그 뒤 하루에 한 번 지운다.
pub async fn run(app: Arc<App>) {
    let mut daily = tokio::time::interval(EVERY);
    loop {
        daily.tick().await;
        match delete_stale_guests(&app.store, &app.game).await {
            Ok(0) => {}
            Ok(guests) => tracing::info!(guests, "오래 들어오지 않은 게스트를 지웠습니다"),
            Err(error) => tracing::error!(%error, "오래된 게스트를 지우지 못했습니다"),
        }
    }
}

/// 접속 중인 캐릭터는 마지막 접속이 아무리 오래되어도 지우지 않는다.
/// 목록을 받은 뒤에 들어온 캐릭터는 들어오면서 마지막 접속 시각이 바뀌어 있다.
async fn delete_stale_guests(store: &Store, game: &mpsc::Sender<Command>) -> Result<u64> {
    let (reply, present) = oneshot::channel();
    game.send(Command::Present { reply }).await?;
    store.delete_stale_guests(&present.await?).await
}

#[cfg(test)]
mod tests {
    use sqlx::Executor;
    use world::{CharacterSave, Config, Map, World};

    use super::*;
    use crate::config::StoreConfig;
    use crate::desk;
    use crate::game::{ClientLink, Game, Login};
    use crate::store::TokenHash;
    use crate::test_database::Database;

    #[tokio::test]
    #[cfg_attr(not(test_database), ignore = "TEST_DATABASE_URL이 없습니다")]
    async fn a_guest_in_play_is_kept_however_old_the_last_login_is() {
        let db = Database::new().await;
        let config = StoreConfig::Postgres(Box::new(db.options()));
        let store = Store::open(&config).await.unwrap();
        for name in ["접속중", "오래됨"] {
            let save = CharacterSave::new_guest(name.to_owned(), 1);
            let created = store.create(TokenHash::of(name), &save, None).await;
            created.unwrap();
        }
        let token = TokenHash::of("접속중");
        let online = store.find(token).await.unwrap().unwrap();

        let map = Map::load(include_bytes!("../../../shared/map.bin")).unwrap();
        let config = Config {
            max_players: 10,
            seed: 1,
            boss_first_ticks: None,
        };
        let (saves, _requests) = mpsc::unbounded_channel();
        let (game, commands) = mpsc::channel(8);
        let world = World::new(config, map);
        let (desk, _inbox) = desk::open();
        let _ended = Game::new(world, saves, desk, Arc::default(), 0)
            .spawn(commands)
            .unwrap();
        let (packets, _packets) = mpsc::channel(64);
        let (kick, _kick) = mpsc::channel(1);
        let (reply, joined) = oneshot::channel();
        let join = Command::Join {
            login: Box::new(Login {
                character: online,
                token,
                save: store.load(token).await.unwrap().unwrap().0,
                mute: None,
            }),
            client: ClientLink {
                datagrams: false,
                packets,
                kick,
            },
            reply,
        };
        game.send(join).await.unwrap();
        assert!(joined.await.unwrap().is_some());

        let long_ago = "UPDATE characters SET last_seen_at = now() - interval '1 year'";
        db.connect().await.execute(long_ago).await.unwrap();
        assert_eq!(delete_stale_guests(&store, &game).await.unwrap(), 1);
        assert!(store.load(token).await.unwrap().is_some());
    }
}
