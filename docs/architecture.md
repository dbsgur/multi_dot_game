# 구조

서버 1대, 게임 루프 1개, 맵 1개. 모든 판정은 게임 루프에서만 한다.

```
브라우저(client/)                 서버 프로세스(crates/server)
  PixiJS 화면, 입력   ──WebTransport──▶ 접속 작업(tokio) ──명령──▶ 게임 루프(전용 스레드, 초당 10번)
                     ◀─또는 WebSocket─                 ◀─프레임──   crates/world
                                                                      │ 30초마다 변경분
  정적 파일은 CDN                       HTTP API(axum)                 ▼
                                        게스트, 로그인, 운영     저장 작업(tokio) ──▶ PostgreSQL
```

| 경로 | 내용 | 의존 |
|---|---|---|
| `crates/protocol` | 바이너리 메시지 | 없음 |
| `crates/world` | 맵, 시야, 이동, 전투 등 게임 규칙 전부. 시계·네트워크·DB·전역 난수를 쓰지 않아 테스트에서 그대로 재현된다 | protocol |
| `crates/server` | 접속 처리, 게임 루프 스레드, HTTP API, 저장 | world, protocol |
| `crates/loadbot` | 봇 1,000개 부하 테스트 | protocol |
| `client` | TypeScript, PixiJS v8, Vite. HUD는 DOM으로 그린다 | |
| `shared` | 서버와 브라우저가 같이 읽는 맵·게임 데이터·프로토콜 예시 | |
| `vendor/wtransport` | wtransport 0.7.2에 함수 하나를 더한 사본. 접속 절차 중에 멈춘 연결을 닫는 데 필요하다. 원본에 같은 기능이 생기면 지운다 | |

## 접속 순서

1. `GET /api/info` → `{ protocol, map_hash, online, signups_open, wt: { url, cert_hash } | null }`.
   `cert_hash`는 개발용 자체 서명 인증서일 때만 들어 있는 SHA-256의 base64이고, 브라우저의 `serverCertificateHashes`에 넣는다.
2. `POST /api/guest` `{ nickname, weapon }` → `{ token, name }`. 이미 토큰이 있으면 건너뛰고, 가입한 사람은 로그인해서 받는다.
3. WebTransport로 접속하고 3초 안에 안 되면 WebSocket(`/ws`)으로 넘어간다.
4. 첫 메시지로 `Hello { version, token }`. 5초 안에 안 오면 끊는다. 성공하면 `Welcome`, 실패하면 `Kick` 후 종료.

### HTTP API

토큰은 `Authorization: Bearer <토큰>`으로 보낸다. 오류 응답은 `{ "error": "<code>", "message": "<한국어>" }` 형식이고, `message`는 그대로 화면에 보여 줄 수 있다.

| 요청 | 본문 | 답 |
|---|---|---|
| `POST /api/guest` | `{ nickname, weapon }` | `{ token, name }` |
| `POST /api/register` | `{ id, password }`와 게스트의 토큰 → 하던 캐릭터로 가입. 옛 토큰은 무효 | `{ token, name }` |
| `POST /api/register` | `{ id, password, nickname, weapon }`, 토큰 없이 → 새 캐릭터 | `{ token, name }` |
| `POST /api/login` | `{ id, password }` | `{ token, name }` |
| `POST /api/logout` | 토큰 | 204. 그 토큰만 무효 |
| `POST /api/password` | `{ old, new }`와 토큰 | `{ token }`. 나머지 토큰은 무효 |
| `POST /api/withdraw` | `{ password }`와 토큰 | 204 |

운영 API는 `ADMIN_TOKEN`을 토큰으로 보낸다. `/metrics`도 같다. `ADMIN_TOKEN`을 정하지 않으면 개발할 때, 곧 `ALLOWED_ORIGINS`가 모두 이 컴퓨터의 주소일 때 이 컴퓨터에서 브라우저 없이 보낸 것만 받는다.

| 요청 | 본문 | 답 |
|---|---|---|
| `GET /admin/reports` | | `{ total, reports }`. 처리하지 않은 것을 오래된 것부터 100개 |
| `POST /admin/reports/{번호}/close` | | 204 |
| `GET /admin/characters/{이름}` | | 레벨, 아이디, 접속 여부, 정지와 채금 등 |
| `POST /admin/characters/{이름}/kick` | `{ reason }` | 204 |
| `POST /admin/characters/{이름}/ban`, `…/mute` | `{ minutes, reason }`. 0분이면 푼다 | 204 |
| `POST /admin/characters/{이름}/admin` | `{ on }` | 204 |
| `POST /admin/characters/{이름}/password` | | `{ password }`. 임시 비밀번호 |
| `POST /admin/notice` | `{ text }` | 204 |
| `POST /admin/signups` | `{ open }`. 서버를 다시 켜면 `SIGNUPS_OPEN`으로 돌아간다 | 204 |
| `GET /admin/log` | | 운영자가 한 일을 최근 것부터 200개 |

`reason`은 비워도 된다. 주소의 이름은 한글 그대로 적거나 `%EB%82%98`처럼 바꿔 적는다.

### 한도

한 곳에서 서버를 붙잡아 두지 못하게 한다. 값은 `.env.example`에 있다.

- 게임 접속은 IP마다 `MAX_CONNECTIONS_PER_IP`개. WebTransport는 `Hello`가 오기 전, QUIC 연결이 맺어질 때부터 센다.
- HTTP 연결은 IP마다 그 4배까지. WebSocket으로 바뀐 연결은 게임 접속으로만 센다.
- HTTP 요청은 10초 안에 끝나지 않으면 끊는다. 본문을 받던 중이면 408로 답한다.
- 비밀번호를 틀리면 아이디마다(`LOGIN_FAILURES_PER_ID`), IP마다(`LOGIN_FAILURES_PER_IP`) 15분 동안 센다. 없는 아이디도 똑같이 센다. 토큰이 있는 사람의 접속은 막지 않는다.
- 비밀번호 해시는 동시에 2개, 기다리는 것은 30개, IP 하나에서 함께 4개까지만 받는다. 넘으면 `busy`로 답한다.
- 접속마다 받는 메시지 수를 제한한다(`MESSAGES_PER_SEC`). WebSocket ping과 pong도 센다.
- 채팅과 걷기의 제한, 공격과 스킬의 대기 시간, 맞은 뒤 회복을 기다리는 시간은 캐릭터가 나간 뒤에도 1분 동안 기억한다. 다시 접속해도 풀리지 않는다.

## 전송 형식

- 서버 프레임: `u32 tick` + 메시지 여러 개. 0.1초 동안의 변화를 한 프레임으로 묶는다.
- 클라이언트 프레임: 메시지 정확히 하나, 최대 1,024바이트.
- **WebSocket**: 바이너리 메시지 하나가 프레임 하나. 이동까지 전부 여기로 간다.
- **WebTransport**: 브라우저가 양방향 스트림 하나를 연다. 그 안에서는 프레임마다 `u32` 길이를 앞에 붙인다.
  `Moves`만 데이터그램으로 따로 보낸다(길이 없음, `u32 tick` + `Moves` 하나, 1,100바이트 이하로 나눔).

데이터그램은 사라지거나 순서가 바뀔 수 있어 다음을 지킨다.

- 이동은 항상 절대 좌표다. 브라우저는 캐릭터마다 마지막으로 적용한 tick을 기억하고 더 오래된 것은 버린다.
- 모르는 id의 이동은 버린다. id는 가장 오래전에 반납된 것부터 다시 써서 늦게 온 데이터그램과 섞이지 않게 한다.
- 어떤 캐릭터가 멈추고 5틱이 지나면 마지막 위치를 스트림으로 한 번 더 보낸다. 마지막 데이터그램이 사라져도 위치가 맞는다.

## 이동

- 0.3초(3틱)에 1칸. 브라우저는 누르는 즉시 화면에서 움직이고 `Step { seq, dir }`를 보낸다.
- 서버는 사람마다 최대 3개까지 줄 세워 두고, 이동 가능 시각이 된 것부터 처리해 `StepAck`로 답한다.
  넘친 요청은 `ok: false`. 막힌 칸이면 방향만 바꾸고 `ok: false`이며, 이때 줄에 남은 요청도 모두 거절한다.
- `ok: false`를 받으면 브라우저는 서버 좌표로 되돌리고, 남은 예측을 버린다.
- 캐릭터끼리는 겹쳐 지나갈 수 있다. 벽과 물만 막는다. 맵 밖은 벽이다.

## 시야

- 맵을 16×16칸 구역 256개로 나누고, 자기 구역 기준 가로 ±2, 세로 ±1(5×3)만 본다.
- 그 안에서 가까운 플레이어 50명(`VIEW_CAP`)만 보인다. 몬스터는 별도로 64마리까지, 보스는 항상 보인다.
- 보이는 목록은 사람마다 5틱에 한 번, 틱마다 1/5씩 나눠서 다시 계산한다. 순간이동하면 즉시, 새로 접속하면 다음 틱에 이동을 처리한 뒤 계산한다.
  `Enter*`의 좌표는 항상 그 프레임의 틱까지 움직인 자리다.
- 이미 보이던 사람은 거리에서 2칸을 빼고 비교해 경계에서 깜빡이지 않게 한다.
- 목록에 들어오면 `Enter*`, 나가면 `Leave`. 보이는 사람이 움직인 틱에만 `Moves`에 넣는다. 자기 자신은 `Moves`에 넣지 않는다.
- 화면은 가로 64칸, 세로 32칸을 넘게 보여주지 않는다(시야 보장 범위).

## 게임 루프와 스레드

- 게임 루프는 전용 OS 스레드에서 100ms 고정 간격으로 돈다. 밀리면 최대 5틱까지만 따라잡고 나머지는 버린다.
- 접속 작업 → 루프: 하나의 채널로 명령(접속, 메시지, 종료, 운영자 명령)을 보낸다.
- 루프 → 접속 작업: 사람마다 크기가 정해진 채널에 `try_send`. 가득 차면 `SLOW`로 끊는다. 루프는 절대 기다리지 않는다.
- 신고와 운영자의 `/` 명령은 저장소를 기다려야 하므로 루프 밖의 창구(`desk.rs`)에 맡기고, 결과는 명령으로 돌려받아 본인에게만 알린다. 줄이 가득 차면 바로 거절한다.
- 한 캐릭터의 접속, 가입, 비밀번호 변경, 탈퇴, 정지는 한 번에 하나씩 한다(`App::turn`). 저장소를 바꾸고 루프에 알릴 때까지 차례를 쥐고 있어서, 그사이에 접속한 쪽이 옛 상태로 들어가지 않는다.
- 저장은 채널로 넘기고, 저장이 끝났다는 답을 받을 때까지 나간 캐릭터를 메모리에 들고 있는다.
  다시 접속하면 DB가 아니라 이 메모리 값을 쓴다(저장 전에 재접속해 옛 상태로 돌아가는 것을 막음).
  다만 게스트·운영자 여부와 정지·채금은 언제나 DB의 것을 쓴다. 저장은 이 값들을 건드리지 않고, 지워진 캐릭터를 되살리지도 않는다.

## 켜고 끄기

- SIGTERM이나 SIGINT를 받으면 모두 내보내고 남은 것을 저장한 뒤 끝난다. DB가 답하지 않으면 20초까지 다시 시도하고, 그래도 안 되면 종료 코드 1로 끝난다.
  그래서 25초는 기다려야 한다. `docker stop`은 기본이 10초이므로 `-t 30`을 준다.
- 강제로 끄거나 죽으면 마지막 저장 뒤의 것, 최대 30초치를 잃는다.
- DB 하나는 서버 하나만 쓴다. 켤 때 advisory lock을 잡고, 다른 서버가 쓰고 있으면 5초 기다렸다가 이유를 적고 끝난다.
  컴퓨터째 사라진 서버의 잠금은 25초쯤 뒤에 풀린다. DB와 끊긴 사이에 다른 서버가 잠금을 잡았으면, 먼저 있던 서버가 모두 내보내고 끝난다.
- `CERT_FILE` 없이 루프백이 아닌 `HTTP_ADDR`로는 시작하지 않는다. 앞에서 TLS를 풀어 주는 서버가 있을 때만 `ALLOW_INSECURE=1`로 연다.

## 설정

환경 변수로 받는다. 전체 목록은 `.env.example`.
