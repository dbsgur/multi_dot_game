# 도트 육성 RPG (가제)

링크를 누르면 바로 들어가서, 모든 접속자가 한 맵에서 함께 사냥하는 웹 도트 RPG.
광고와 결제가 없는 비영리 게임이다.

- [구조](docs/architecture.md)
- [게임 규칙](docs/game-rules.md)
- [무기, 스킬, 전념, 보상 나누기](docs/weapons.md)
- [가입, 첫 안내, 신고와 차단, 운영자](docs/accounts.md)
- [전투와 저장 규약](docs/combat.md)
- [무엇을 왜 정했는지](docs/planning-log.md)
- [관문 기록](docs/gates.md)
- [에셋과 라이선스](docs/assets.md)

## 처음부터 실행하기

필요한 것: Docker, [rustup](https://rustup.rs)(Rust 버전은 `rust-toolchain.toml`을 따른다), Node 24, pnpm.

```
docker compose up -d --wait       # 개발용 PostgreSQL (127.0.0.1:5433)
cp .env.example .env
cargo run --release -p server     # 게임 서버 (http://127.0.0.1:8090)
```

다른 터미널에서:

```
cd client
pnpm install
pnpm dev                          # http://localhost:5173
```

브라우저로 http://localhost:5173 을 연다. 창을 하나 더 열려면 시크릿 창을 쓴다. 같은 창에서는 같은 캐릭터로 이어진다.
Docker가 없으면 `.env`에서 `DATABASE_URL`을 지우고 `MEMORY_STORE=1`을 쓴다. 서버를 끄면 캐릭터가 사라진다.

DB를 멈추려면 `docker compose stop`. `docker compose down -v`는 캐릭터까지 지운다.

## 시험

```
TEST_DATABASE_URL=postgres://mdg:mdg@127.0.0.1:5433/mdg cargo test --workspace
cd client && pnpm typecheck && pnpm test && pnpm e2e
```

- `TEST_DATABASE_URL`이 없으면 DB 시험은 건너뛴다. 시험마다 DB를 따로 만들고 지우므로 개발용 캐릭터는 그대로 남는다.
- `pnpm e2e`에는 구글 크롬이 필요하다. 포트 8090, 4433, 5173을 쓰므로 켜 둔 서버와 `pnpm dev`를 끄고 실행한다.
- 봇 1,000개 부하 시험은 [관문 기록](docs/gates.md)에 있다.

## 그 밖의 도구

| 명령 | 하는 일 |
|---|---|
| `cargo run -p world --bin genmap` | `shared/map.bin`을 다시 만든다 |
| `cargo run --release -p world --example balance` | 무기마다 30레벨까지 걸리는 시간, 둘이 함께일 때의 벌이, 보스를 잡는 시간을 잰다 |
| `cargo run --release -p world --example tick_bench` | 1,000명이 있을 때 틱 하나에 걸리는 시간을 잰다 |
| `node client/art/build.mjs` | 그림을 다시 만든다 |
| `scripts/backup.sh`, `scripts/restore.sh` | DB 백업과 복원 |
