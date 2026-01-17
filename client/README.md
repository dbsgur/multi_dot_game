# 클라이언트

TypeScript, PixiJS v8, Vite. 게임 화면은 Pixi로, 나머지(처음 화면, 체력과 스킬, 채팅, 지도)는 DOM으로 그린다.

```
pnpm install
pnpm dev        # http://localhost:5173
pnpm test       # 단위 테스트
pnpm e2e        # 서버와 클라이언트를 띄워 크롬으로 시험
```

Node 24와 [게임 서버](../crates/server)가 필요하다. 서버 주소가 다르면 `VITE_API_BASE`로 넘긴다(기본 `http://localhost:8090`).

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
| 1 2 3 | 스킬 |
| Tab, 몬스터 누르기 | 대상 고르기. Esc로 푼다 |
| Enter | 대화 |

공격과 스킬은 화면 아래 단추로도 쓴다.

## 시험할 때

- 주소 뒤에 `?transport=ws` 또는 `?transport=wt`를 붙이면 그 방식으로만 접속한다.
- 개발 서버이거나 주소에 `?debug`가 있으면 `window.__game`으로 내 위치와 능력치, 고른 대상, 보이는 캐릭터, fps, 응답 시간을 볼 수 있다.
- `e2e/client.spec.ts`와 `e2e/combat.spec.ts`는 가짜 서버로 화면만 시험한다.
  `e2e/multiplayer.spec.ts`는 진짜 서버로 두 사람의 이동과 대화를, `e2e/hunt.spec.ts`는 새 캐릭터가 마을을 나가 첫 몬스터를 잡는 것까지 시험한다.
  이미 떠 있는 것을 쓰려면 `E2E_API_BASE`, `E2E_CLIENT_URL`로 주소를 넘긴다.

## 글꼴

[Galmuri11](https://github.com/quiple/galmuri)을 고치지 않고 쓴다. SIL OFL 1.1이고 라이선스 전문은 `public/licenses/Galmuri-OFL.txt`로 함께 배포된다.
