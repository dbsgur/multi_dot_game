# 클라이언트

TypeScript, PixiJS v8, Vite. 게임 화면은 Pixi로, 나머지(처음 화면, 체력과 스킬, 채팅, 지도)는 DOM으로 그린다.

```
pnpm install
pnpm dev        # http://localhost:5173
pnpm test       # 단위 테스트
pnpm e2e        # 서버와 클라이언트를 띄워 크롬으로 시험
```

Node 24와 [게임 서버](../crates/server)가 필요하다. 서버 주소가 다르면 `VITE_API_BASE`로 넘긴다(기본 `http://localhost:8090`). 화면 포트를 바꾸면(`pnpm dev --port N`) 서버의 `ALLOWED_ORIGINS`에도 `http://localhost:N`을 넣는다. 넣지 않으면 서버가 거절해 "서버에 연결할 수 없습니다"만 보인다.

| 경로 | 내용 |
|---|---|
| `src/net` | 프로토콜, WebTransport·WebSocket, 다시 접속하기 |
| `src/game` | 이동 예측, 다른 사람 움직임 잇기, 대상 고르기와 공격 간격, 화면 상태. Pixi와 DOM을 쓰지 않아 단위 테스트로 검사한다 |
| `src/render` | Pixi 화면. 그림 이름은 `sheet.ts`에만 있고, 없는 그림은 대용 그림으로 채운다 |
| `src/ui` | DOM 화면 |
| `src/game.ts` | 위 넷을 잇는 한 번의 접속 |
| `art`, `public/art` | [그림](art/README.md) |

## 조작

| 키 | 하는 일 |
|---|---|
| 방향키, W A S D | 걷기 |
| Space(누르고 있기) | 공격. 고른 대상이 없으면 가장 가까운 몬스터를 때린다 |
| 1~9 | 스킬. 지팡이, 오브, 염주는 대상을 저절로 고르고, 나머지 무기는 바라보는 쪽의 몬스터에게 쓴다. 맞힐 몬스터가 없으면 바라보는 쪽의 허공에 쓴다. 9는 전념 여섯에 열리는 필살기 |
| Z | 이동 스킬. 바라보는 쪽으로 3~6칸을 한 번에 가고 벽 앞에서 멈춘다. 활만 본 채 뒤로 물러난다 |
| Q | 다음 무기로 바꾸기. 무기 칸이 둘이면 예비 무기와 바꾼다 |
| Shift+1~9 | 무기걸이의 무기 들기. 환생해서 무기 칸을 늘렸을 때만 된다 |
| E, R | 체력 물약, 마력 물약 |
| Tab, 몬스터 누르기 | 때릴 대상 고르기 |
| 나 또는 다른 사람 누르기 | 치유할 사람 고르기. 고르지 않으면 가장 다친 사람을 치유한다 |
| Esc | 열린 창 닫기, 고른 대상 풀기 |
| Enter | 대화. 말한 사람의 이름을 누르면 차단하거나 신고한다 |
| I(또는 B) | 가방 |
| F, 사람 누르기 | 안전지대에서 상점과 대장간 |
| O | 환생. 30레벨이 되면 할 수 있다 |
| P | 내 계정. 가입, 비밀번호, 차단한 사람 |
| M | 지도. 안전지대에서는 가 본 다른 안전지대로 바로 이동 |
| H | 도움말 |

공격, 스킬, 물약, 창은 화면의 단추로도 쓴다. 창은 하나씩 열리고, 열려 있어도 걷고 싸울 수 있다.

## 시험할 때

- 주소 뒤에 `?transport=ws` 또는 `?transport=wt`를 붙이면 그 방식으로만 접속한다.
- 개발 서버이거나 주소에 `?debug`가 있으면 `window.__game`으로 내 위치와 능력치, 가방, 전념, 재사용 대기, 고른 대상, 보이는 캐릭터와 걸린 효과, 보스, fps, 응답 시간을 볼 수 있다.
- `client`, `combat`, `battle`, `news`, `title`, `bag`, `town`, `account`, `rebirth`, `ultimate`, `aura`, `map`, `travel`은 가짜 서버(`e2e/support/fake-server.ts`)로 화면만 시험한다.
  `e2e/multiplayer.spec.ts`는 진짜 서버로 두 사람의 이동과 대화를, `e2e/hunt.spec.ts`는 새 캐릭터가 마을을 나가 첫 몬스터를 잡는 것까지 시험한다. `e2e/travel.spec.ts`의 마지막 시험도 진짜 서버로 한다.
  이미 떠 있는 것을 쓰려면 `E2E_API_BASE`, `E2E_CLIENT_URL`로 주소를 넘긴다. 한 번에 새 캐릭터를 여덟 만들어 두 번째부터 IP 한도(시간당 10명)에 걸리므로, 되풀이하려면 그 서버를 `GUESTS_PER_IP_HOUR=1000 GUESTS_PER_IP_DAY=1000`으로 띄운다.

## 글꼴

[Galmuri11](https://github.com/quiple/galmuri)을 고치지 않고 쓴다. SIL OFL 1.1이고 라이선스 전문은 `public/licenses/Galmuri-OFL.txt`로 함께 배포된다.
