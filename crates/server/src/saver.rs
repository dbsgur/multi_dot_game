use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use world::CharacterSave;

use crate::game::Command;
use crate::store::{CharacterId, Store};

const RETRY_AFTER: Duration = Duration::from_secs(1);
const BATCH: usize = 512;

pub struct SaveRequest {
    pub character: CharacterId,
    /// 요청마다 커지는 번호. 끝났다고 알릴 때 어느 요청인지 구분한다.
    pub seq: u64,
    pub save: CharacterSave,
}

/// 저장 요청을 모아서 저장소에 쓴다. 성공할 때까지 다시 시도하고,
/// 게임 루프가 끝나면 남은 것을 모두 쓴 뒤 끝난다.
pub async fn run(
    store: Arc<Store>,
    mut requests: mpsc::UnboundedReceiver<SaveRequest>,
    game: mpsc::Sender<Command>,
) {
    let mut incoming = Vec::with_capacity(BATCH);
    let mut batch = HashMap::new();
    let mut seqs = HashMap::new();
    while requests.recv_many(&mut incoming, BATCH).await > 0 {
        loop {
            // 같은 캐릭터는 나중 것만 남긴다.
            for request in incoming.drain(..) {
                seqs.insert(request.character, request.seq);
                batch.insert(request.character, request.save);
            }
            match store.save(&batch).await {
                Ok(()) => break,
                Err(error) => {
                    tracing::error!(%error, characters = batch.len(), "저장 실패, 다시 시도합니다");
                    tokio::time::sleep(RETRY_AFTER).await;
                    while let Ok(request) = requests.try_recv() {
                        incoming.push(request);
                    }
                }
            }
        }
        batch.clear();
        _ = game.send(Command::Saved(seqs.drain().collect())).await;
    }
}
