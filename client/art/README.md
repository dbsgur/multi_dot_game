# 그림

게임에 쓰는 픽셀 그림을 코드로 만든다. 외부 그림은 쓰지 않는다.

```
node client/art/build.mjs
```

| 결과 | 내용 |
|---|---|
| `client/public/art/atlas.png`, `atlas.json` | 게임이 읽는 스프라이트 시트. 같은 코드면 항상 같은 파일이 나온다 |
| `client/art/preview.png` | 전체 그림을 4배로 늘리고 이름을 붙인 검토용 |
| `client/art/scene.png` | 실제 화면처럼 배치해 본 검토용. 게임에는 쓰지 않는다 |

`shared/data`의 타일, 몬스터, 아이템, 스킬, 직업 중 그림이 없는 것이 있으면 오류로 끝난다.

## 불러오기

Pixi v8은 `atlas.json`의 `scaleMode`를 읽지 않으므로 직접 넘겨야 흐려지지 않는다.

```ts
await Assets.load({ src: '/art/atlas.json', data: { textureOptions: { scaleMode: 'nearest' } } });
```

## 이름과 크기

`frames`의 `anchor`가 기본 기준점으로 들어간다. 캐릭터, 몬스터, `prop/`은 아래 가운데(0.5, 1), 이펙트는 가운데(0.5, 0.5), 타일과 아이콘은 왼쪽 위(0, 0).
아래 가운데 기준인 그림은 칸의 아래 가운데 `(x * 16 + 8, y * 16 + 16)`에 놓는다.

### 타일 16×16

- `tile/<이름>`이 기본이고 `tile/<이름>#1`, `#2`, …가 변형이다. 어떤 변형끼리 붙여도 이음새가 맞으니 좌표로 섞어 고르면 된다. 개수는 이름마다 다르므로 `frames`에서 세어 쓴다.
- 나무, 돌, 울타리 타일에는 바닥과 그림자가 같이 그려져 있다. `tree`는 풀, `dead_tree`는 마른 풀, `dark_tree`는 재 바닥이다.
- `tile/shop_npc`, `tile/smith_npc`는 멍석 깔린 바닥만 있다. 사람은 `prop/`에 있다.

### 세워 그리는 것 `prop/<이름>`

타일을 먼저 깔고, 그 위에 캐릭터와 함께 y 순서로 그린다.

| 이름 | 크기 | |
|---|---|---|
| `prop/tree`, `prop/dark_tree`, `prop/dead_tree` | 24×32 | `#1` 변형이 있다 |
| `prop/rock` | 16×16 | 타일 `rock`은 풀 바닥이다. 다른 바닥에 놓을 때 바닥 타일 + 이 그림 |
| `prop/shop_npc`, `prop/smith_npc` | 24×28 | |
| `prop/house_front` | 16×16 | 아래 "집" 참고. `#1`은 문 |

### 집

`house`를 직사각형으로 깔면 `tile/house`(초가지붕)가 이어진다. 바로 아래 칸이 `house`가 아닌 칸에는 `tile/house` 대신 `prop/house_front`(처마와 벽)를 그린다. 그 줄의 가운데 칸 하나는 `prop/house_front#1`(문)로 한다.
바로 위 칸이 `house`가 아닌 칸에는 `prop/house_ridge`(용마름, 16×16)를 겹쳐 그린다.
`wall`은 돌담이고 어느 방향으로 이어도 된다.

### 캐릭터 16×24

- `player/<swordsman|mage>/<down|up|side>/<0|1|2>`: 0은 서 있기, 1과 2는 걷기. 걸을 때 1 → 0 → 2 → 0 순서로 돌린다.
- `player/<직업>/attack/<down|up|side>`: 한 장.
- `player/dead`: 직업 공통. 떠오르는 혼불이다.
- `side`는 왼쪽을 본다. 오른쪽은 `scale.x = -1`.

### 몬스터

`monster/<key>/<0|1>`, `boss/ashen_imugi/<0|1>`. 두 장을 번갈아 보여준다. 모두 왼쪽을 본다.

### 이펙트

기준점은 가운데. 실제 범위와 크기가 맞으니 늘리지 않고 그대로 쓴다.

| 이름 | 장수 | 크기 | |
|---|---|---|---|
| `fx/slash` | 4 | 32×32 | 왼쪽으로 베는 모양. 다른 방향은 돌려 쓴다 |
| `fx/hit` | 3 | 24×24 | |
| `fx/fire` | 5 | 48×48 | 화염구 범위 3×3칸 |
| `fx/ice` | 4 | 80×80 | 빙결진 범위 5×5칸. 묶여 있는 동안 2번을 유지하고 3번으로 끝낸다. 바닥에 까는 편이 낫다 |
| `fx/heal` | 4 | 32×32 | 회복된 사람마다 하나 |
| `fx/guard` | 3 | 32×32 | 비치는 방패. 캐릭터 가운데에 겹친다. 이어서 보일 때는 1과 2를 번갈아 쓴다 |
| `fx/slam` | 4 | 112×112 | 내려치기 범위 7×7칸 |
| `fx/slam_warning` | 2 | 112×112 | 바닥에 깐다. 두 장을 번갈아 깜빡인다 |
| `fx/levelup` | 4 | 32×48 | 기준점이 아래 가운데 |

### 아이콘 16×16

`item/<key>`, `item/hp_potion`, `item/mp_potion`, `item/gold`, `skill/<key>`. 고급은 옥빛 테두리, 희귀는 금빛 테두리와 반짝임이 있다.

### 그 밖

- `ui/shadow` 16×8: 발밑 그림자. 기준점은 가운데이고 칸 아래 가운데에서 2픽셀 위에 놓는다.
- `ui/target` 20×12: 대상 표시. 발밑 그림자와 같은 자리에 깐다.
- `ui/chat_tail` 7×5: 말풍선 꼬리. 기준점은 위 가운데. 바탕 `#fbf5e3`, 테두리 `#1d1a26`이니 말풍선도 같은 색으로 한다.

## 고칠 때

색은 `palette.mjs`에만 있다. 그림은 `sprites/`에 글자 그림이나 작은 그리기 함수로 들어 있고, `sprites/index.mjs`가 이름을 붙인다.
