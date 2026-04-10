# 그림

게임에 쓰는 픽셀 그림을 코드로 만든다. 외부 그림은 쓰지 않는다.

```
node client/art/build.mjs
```

| 결과 | 내용 |
|---|---|
| `client/public/art/atlas.png`, `atlas.json` | 게임이 읽는 스프라이트 시트. 같은 코드면 항상 같은 파일이 나온다 |
| `client/public/art/aura/*.png` | 환생을 거듭한 사람의 오라. 색과 크기마다 한 장이고 처음 필요할 때 따로 받는다 |
| `client/art/preview.png` | 전체 그림을 4배로 늘리고 이름을 붙인 검토용 |
| `client/art/auras.png` | 오라를 바닥마다 놓아 본 검토용 |
| `client/art/scene.png` | 실제 화면처럼 배치해 본 검토용. 게임에는 쓰지 않는다 |

`shared/data`의 타일, 몬스터, 아이템, 스킬, 무기, 지속 효과 중 그림이 없는 것이 있으면 오류로 끝난다.
아직 `shared/data`에 넣지 않은 데이터는 폴더를 `ART_DATA`로 넘기면 함께 검사한다. 예: `ART_DATA=<데이터 폴더> node client/art/build.mjs`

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
- `tile/sky_hole_edge`는 구멍의 위쪽 가장자리다. 딛고 선 땅의 두께가 보인다.

어떻게 놓는지는 `shared/data/tiles.json`이 정한다. 화면의 코드는 타일의 이름을 모른다.

| 값 | 뜻 |
|---|---|
| `color` | 지도와 대용 그림의 색 |
| `barren` | 풀이 없는 맨땅 |
| `on_barren` | 옆 칸이 맨땅이면 `tile/<이름>` 대신 `tile/<그 맨땅>`을 깔고 `prop/<이름>`을 놓는다 |
| `ground` | 바닥이 같이 그려져 있지 않은 것의 바닥. 다른 타일의 이름이다. `tile/<바닥>`을 깔고 `prop/<이름>`을 세운다. `tile/<이름>`은 없어도 된다. 둘레에 그 바닥이 없거나 값이 `near`면 옆 칸의 걷는 땅을 깐다 |
| `soil` | `tile/<이름>`에 같이 그려진 바닥. 술을 얹을 때 쓴다 |
| `edge` | 땅의 높이. 맞닿은 두 땅 가운데 큰 쪽의 술이 작은 쪽으로 넘어온다. 같으면 술이 없다 |
| `hole` | 위쪽 칸이 같은 것이 아니면 `tile/<이름>_edge`를 깐다 |
| `pair` | 길 양옆에 마주 서는 것. `prop/<이름>`은 오른쪽, `#1`은 왼쪽 것이고 변형이 아니다 |
| `building` | 지붕과 용마름과 앞면으로 나눠 그린다. 아래 "건물" 참고 |
| `bridge` | 긴 쪽으로 건너는 널다리. 옆으로 건너면 눕혀 그린다 |
| `npc` | 말을 걸 수 있는 사람. `shop`은 상점, `smith`는 대장간. 여러 곳에 놓아도 된다 |

### 땅의 가장자리 술 16×16

`fringe/<땅>/<left|right|top|bottom>`. 그 쪽에 있는 땅이 이 칸으로 3~6픽셀 넘어온 들쭉날쭉한 띠다. 바닥 타일에서 저절로 오려 내므로 따로 그리지 않는다.
옆의 땅이 이 칸의 땅보다 높으면(`edge`) 바닥 위에 겹치고, 여러 쪽이면 높은 것을 나중에 그린다. 처음 시작하는 땅(가운데 256×256칸)의 칸에는 얹지 않는다.

### 세워 그리는 것 `prop/<이름>`

타일을 먼저 깔고, 그 위에 캐릭터와 함께 y 순서로 그린다.

| 이름 | 크기 | |
|---|---|---|
| `prop/tree`, `prop/dark_tree`, `prop/dead_tree` | 24×32 | `#1` 변형이 있다 |
| `prop/rock` | 16×16 | 타일 `rock`은 풀 바닥이다. 다른 바닥에 놓을 때 바닥 타일 + 이 그림 |
| `prop/shop_npc`, `prop/smith_npc` | 24×28 | |
| `prop/house_front` | 16×16 | 아래 "건물" 참고. `#1`은 문 |
| 바깥 땅의 나무, 기둥, 등, 바위 | 24×32 | 여럿이면 `#1`이 변형이다. 이름은 타일과 같다 |
| `prop/iron_fence`, `prop/signpost` | 16×24 | 울타리는 옆 칸과 이어진다. 팻말의 글은 화면이 그 위에 적는다 |
| `prop/<상인>_<안전지대>` | 24×28 | 안전지대마다 옷 색만 다르다. 이름은 `zones.json`의 `key`이고, 없으면 `prop/<상인>`을 쓴다 |

### 건물

`house`를 직사각형으로 깔면 `tile/house`(초가지붕)가 이어진다. 바로 아래 칸이 `house`가 아닌 칸에는 `tile/house` 대신 `prop/house_front`(처마와 벽)를 그린다. 그 줄의 가운데 칸 하나는 `prop/house_front#1`(문)로 한다.
바로 위 칸이 `house`가 아닌 칸에는 `prop/house_ridge`(용마름, 16×16)를 겹쳐 그린다. `building`인 타일은 모두 이름만 바꿔 이렇게 그린다.
`castle_wall`은 두께가 한 칸인 성벽이다. 지붕 자리가 성벽 위의 길이고 문 자리에는 금이 간 앞면이 온다.
`wall`은 돌담이고 어느 방향으로 이어도 된다.

### 캐릭터 16×24

- `player/<무기>/<down|up|side>/<0|1|2>`: 0은 서 있기, 1과 2는 걷기. 걸을 때 1 → 0 → 2 → 0 순서로 돌린다.
- `player/<무기>/attack/<down|up|side>`: 한 장. 높이는 24 그대로이고 무기가 나간 만큼 옆으로 넓다(16~32). 몸이 제자리에 오도록 `anchor.x`가 0.5가 아닌 것이 많으니 꼭 `anchor`대로 놓는다. 뒤집을 때도 그 기준점으로 뒤집으면 맞는다.
- `player/dead`: 무기에 상관없이 같다. 떠오르는 혼불이다.
- `edge/<무기>/…`: `player/<무기>/…`마다 같은 크기와 기준점으로 한 장씩 있다. 그림이 아니라 무기가 보이는 자리다. 둘레의 선은 밝은 색, 안쪽은 어두운 색으로 칠해져 있고, 몸이나 손에 가린 칸은 비어 있다. 강화한 무기의 테두리와 빛을 이 자리에 맞춰 그린다. 무기의 층은 `figure.mjs`의 `armed`로 표시한다.
- `side`는 왼쪽을 본다. 오른쪽은 `scale.x = -1`.

몸 비율은 무기가 바뀌어도 같고 머리와 옷과 무기가 바뀐다. 무기마다 다른 사람이라 수염, 귀, 살갗 색도 다르다. 1배에서는 머리 모양과 옷 색으로 알아보게 했다.

| 무기 | 머리 | 옷 | 든 것 |
|---|---|---|---|
| `glaive` | 붉은 술을 단 녹색 두건, 가슴까지 내려오는 검은 수염 | 금테 두른 녹색 전포 | 키만 한 언월도 |
| `katana` | 눈만 내놓은 두건과 복면, 뒤로 날리는 붉은 머리띠 | 짙은 쪽빛 옷, 붉은 허리띠 | 붉은 칼집. 공격할 때만 뽑는다 |
| `twin_blades` | 챙 넓은 검은 갓, 구슬 갓끈 | 옥색 도포, 붉은 술띠 | 양손에 짧은 칼 |
| `great_shield` | 뿔 달린 쇠투구, 두 갈래로 땋은 붉은 수염 | 두꺼운 쇠 어깨 | 턱 밑에서 발끝까지 몸을 가리는 무쇠 장방패(12×11, 칼과 방패의 둥근 방패는 8×8). 금테에 망치를 새겼다. 건틀릿 |
| `sword_shield` | 금 십자를 세운 흰 투구, 사슬 두건 | 금 십자를 놓은 흰 겉옷, 등에는 십자를 수놓은 푸른 망토 | 금 십자를 새긴 푸른 둥근 방패, 곧은 칼 |
| `staff` | 비녀를 꽂은 흰 상투, 허리까지 내려오는 흰 수염 | 보랏빛 두루마기 | 불씨를 단 지팡이 |
| `bow` | 긴 금발, 뾰족한 귀, 옥빛 머리테 | 흰 소매에 풀빛 조끼 | 활, 등에 화살통 |
| `orb` | 끝이 꺾인 검은 꼬깔모자, 붉은 긴 머리 | 보랏빛 깃의 검은 옷 | 곁에 떠 있는 보랏빛 구슬. 쏠 때도 제자리에서 밝아지기만 하고, 손끝에서 검은 탄이 나간다 |
| `beads` | 풀빛 살갗의 민머리, 뾰족한 귀, 위로 솟은 엄니 | 잿빛 승복에 주황 가사 | 목에 건 옥빛 염주, 맨주먹 |

### 몬스터

`monster/<key>/<0|1>`, `boss/ashen_imugi/<0|1>`. 두 장을 번갈아 보여준다. 모두 왼쪽을 본다.

크기는 종마다 다르고 `frames`에 있다. 뒤 구역일수록 크다. 마지막 사냥터인 우주의 것이 가장 커서, 맨 끝의 것은 보스(64×64)보다 크다.

| 구역 | 몬스터와 크기 |
|---|---|
| 별가루 벌판 | `void_drop` 32×28, `alien_scout` 36×44, `void_stalker` 52×40 |
| 일그러진 땅 | `strange_color` 48×48, `mi_go` 52×48, `rahu` 68×56 |
| 잠든 도시 | `nameless_wing` 60×48, `rope_horror` 64×56, `rlyeh_sleeper` 76×76 |

큰 그림도 작은 그림과 도트의 크기가 같다. 늘려서 만들지 않고 그 크기로 그린다.

### 이펙트

기준점은 가운데. `levelup`, `thunder`, `stone`, `revive`만 아래 가운데다(필살기는 아래에 따로 적는다). 실제 범위와 크기가 맞으니 늘리지 않고 그대로 쓴다.

방향이 있는 그림은 두 가지다. 뒤집힌 그림이 되지 않게 반대쪽은 돌리지 말고 `scale.x = -1`로, 위아래는 90도 돌려 쓴다.

- **몸에서 나가는 것은 왼쪽**을 본다(캐릭터의 `side`와 같다): `slash`, `arc`, `thrust`, `fist`, `dash`
- **날아가거나 이어지는 것은 오른쪽**을 본다: `arrow`, `bolt_*`, `moon`, `line`, `line_tip`

| 이름 | 장수 | 크기 | |
|---|---|---|---|
| `fx/slash` | 4 | 32×32 | 한 칸 베기 |
| `fx/arc` | 4 | 80×80 | 앞쪽 두 칸 반원. 가운데가 시전자다 |
| `fx/line`, `fx/line_tip` | 4 | 16×16 | 한 칸짜리 직선. `line`을 칸마다 이어 놓고 마지막 칸만 `line_tip` |
| `fx/whirl_small`, `whirl`, `whirl_large` | 4 | 48, 80, 112 | 반경 1, 2, 3칸을 도는 베기 |
| `fx/thrust` | 3 | 48×16 | 찌르기 |
| `fx/fist` | 3 | 32×32 | 주먹. 대상 위에 놓는다 |
| `fx/arrow` | 2 | 23×7 | 날아가는 동안 번갈아 |
| `fx/bolt_fire`, `bolt_ice`, `bolt_orb` | 3 | 30×17, 30×13, 28×17 | 날아가는 동안 되풀이 |
| `fx/moon` | 3 | 32×48 | 날아가는 검기. 0으로 나와 1로 날고 2로 사라진다 |
| `fx/hit` | 3 | 24×24 | |
| `fx/fire` | 5 | 48×48 | 화염구 범위 3×3칸 |
| `fx/ice` | 4 | 80×80 | 빙결진 범위 5×5칸. 묶여 있는 동안 2번을 유지하고 3번으로 끝낸다. 바닥에 까는 편이 낫다 |
| `fx/thunder` | 4 | 32×64 | 아래 가운데가 맞는 칸의 발밑이다 |
| `fx/meteor` | 5 | 112×112 | 0, 1은 떨어지는 별, 2부터 터진다. 피해 숫자는 2번에 맞춘다 |
| `fx/stone` | 4 | 32×40 | 솟는 돌기둥. 2번을 잠깐 유지한다 |
| `fx/rain` | 4 | 112×112 | 화살비 범위 7×7칸 |
| `fx/quake` | 4 | 80×80 | 내려치기 범위 5×5칸. 바닥에 깐다 |
| `fx/petals` | 4 | 48×48 | 주변 한 칸을 베며 흩날리는 꽃잎 |
| `fx/poison`, `fx/blood` | 4, 3 | 32×32, 24×24 | 맞은 대상 위 |
| `fx/dash` | 3 | 48×16 | 달려온 자취. 그림의 왼쪽 끝을 캐릭터 등에 붙인다 |
| `fx/heal`, `fx/mana` | 4 | 32×32 | 회복된 사람마다 하나 |
| `fx/buff`, `fx/debuff` | 4 | 32×32 | 걸린 대상마다 하나. 화살표가 몸 양옆으로 지나가 얼굴을 가리지 않는다 |
| `fx/guard`, `fx/shield` | 3 | 32×32 | 받는 피해를 줄이는 방패, 대신 막는 보호막. 캐릭터 가운데에 겹치고 1과 2를 번갈아 쓴다 |
| `fx/taunt` | 4 | 48×48 | 도발한 사람 |
| `fx/stun` | 3 | 28×14 | 기절한 동안 머리 위에서 되풀이 |
| `fx/slam` | 4 | 112×112 | 보스 내려치기 범위 7×7칸 |
| `fx/slam_warning` | 2 | 112×112 | 바닥에 깐다. 두 장을 번갈아 깜빡인다 |
| `fx/levelup` | 4 | 32×48 | |
| `fx/revive` | 5 | 32×48 | 부활한 자리 |

`heal`, `mana`, `buff`, `debuff`, `guard`, `shield`, `taunt`는 몸 가운데(발에서 약 10픽셀 위)에 맞춘다.

### 필살기 이펙트

화면은 넓게는 64×32칸(1024×512)이다. 그만한 그림을 만들지 않고, 작은 그림을 옮기거나 이어 붙여 채운다. 늘리지 않는다. 온 화면이 번쩍이는 그림은 없다. 범위가 둘레 여덟 칸으로 정해진 염주만 그 범위를 한 장으로 그린다.
시간은 한 장면이 처음부터 끝까지 보이는 시간이고, 칸은 16픽셀이다. 기준점은 따로 적지 않으면 가운데다.

| 이름 | 장수 | 크기 | 시간 | |
|---|---|---|---|---|
| `fx/crescent` | 4 | 60×160 | 640ms | 언월도. 오른쪽으로 날아가는 큰 검기. 높이가 열 칸이다 |
| `fx/cut`, `fx/cut_tip` | 4 | 48×24 | 640ms | 카타나. 한 줄로 잇는 베인 자국. 세 칸 길이라 좌우로 이음새가 맞고, `cut_tip`은 오른쪽 끝이다 |
| `fx/rend` | 4 | 128×28 | 360ms | 조선쌍칼. 여덟 칸짜리 휜 칼자국 하나. 뾰족한 두 끝까지 그려져 있어 그대로 흩뿌린다 |
| `fx/fracture`, `fx/fracture_tip` | 4 | 64×48 | 900ms | 큰 방패. 갈라진 땅. 네 칸 길이로 좌우가 이어진다. `flipY`를 해도 이음새가 맞는다. 바닥에 깐다 |
| `fx/cavalry` | 4 | 64×56 | 70ms마다 되풀이 | 칼과 방패. 오른쪽으로 달리는 기마병의 넋. 기준점은 아래 가운데 |
| `fx/pillar` | 5 | 64×74 | 420ms | 지팡이. 벼락 기둥의 밑동. 기준점이 바닥 고리의 가운데라 맞는 칸의 가운데에 놓는다. 위로 꼭 네 칸이다 |
| `fx/pillar_top` | 5 | 48×64 | 420ms | 기둥의 위쪽 한 토막(네 칸). 위아래로 이어진다. 기준점은 아래 가운데. 마지막 장은 빈 그림이다 |
| `fx/volley` | 5 | 48×80 | 600ms | 활. 3×3칸에 꽂히는 화살 열한 대. 기준점이 그 세 칸의 가운데다 |
| `fx/palm` | 5 | 270×270까지 | 700ms | 염주. 범위 17×17칸을 덮는 금빛 손바닥 하나. 손끝이 위를 본다. 0은 내려오는 비치는 손, 1에 땅을 치고, 2와 3에 고리가 퍼지고, 4는 흩어지는 금가루다. 빈 가장자리를 잘라 장마다 크기가 다르지만 가운데는 같다 |
| `fx/venom` | 2 | 96×128 | | 오브. 사방으로 이어지는 빗줄기 무늬. **차례로 넘기는 장이 아니라 층이다.** 0은 앞의 굵은 비, 1은 뒤의 가는 비. 기준점은 왼쪽 위 |
| `fx/venom_splash` | 4 | 13×9 | 260ms | 빗방울이 바닥에서 튀는 물관 |

몇 개를 어디에 언제 놓는지는 `src/game/ultimates.ts`에, 독의 비는 `src/render/rain-layer.ts`에 있다. 아래는 그림을 쓰는 법이다.

- **언월도**: 왼쪽으로 날아가는 것은 `scale.x = -1`.
- **카타나**: 기울여 놓으면 틈이 보일 수 있으니 두 픽셀씩 겹친다. 반대쪽 끝은 `cut_tip`을 180도 돌린다. 2번 장의 검은 틈이 베인 자리다.
- **조선쌍칼**: 어느 쪽으로 돌려도 된다. 반은 180도 더 돌려 섞는다.
- **큰 방패**: 하나 걸러 `flipY`, 맨 끝은 `fracture_tip`. 돌려 놓으므로 두 픽셀씩 겹친다.
- **칼과 방패**: 앞뒤를 들쭉날쭉하게 놓고, 위에 있는 것부터 그린다.
- **지팡이**: `pillar` 하나와 그 위로 네 칸마다 `pillar_top`을 화면 위 끝까지, 모두 같은 순간에 시작한다. 같은 자리에 되풀이하지 않는다.
- **활**: 위에 있는 것부터 그린다.
- **염주**: 시전자의 칸에 가운데를 맞춰 하나만 놓는다. 돌리거나 뒤집지 않는다. 화면 흔들림과 피해 숫자는 1번 장에 맞춘다.
- **오브**: 두 층을 화면에 깔고 왼쪽 1에 아래 3의 비율로 무늬를 민다. 앞 층이 더 빠르다. 가로는 96, 세로는 128픽셀마다 처음으로 돌리면 끊기지 않는다.

### 스킬마다 어울리는 이펙트

`×3`은 0.07초쯤 어긋나게 여러 번, `→`는 앞의 것이 닿은 뒤에. 적을 때리는 스킬에는 맞은 대상마다 `hit`이 함께 나온다.

| 무기 | 스킬 → 이펙트 |
|---|---|
| 기본 공격 | 언월도·카타나·쌍칼·칼방패 `slash`, 큰 방패·염주 `fist`, 지팡이 `bolt_fire`, 활 `arrow`, 오브 `bolt_orb` |
| 언월도 | `sweep` arc · `thrust` line 3칸 · `whirl` whirl · `charge` dash → stun · `dragon` whirl_large · `ankle` arc → debuff · `spirit` buff · `moon` moon이 여섯 칸을 날아감 |
| 카타나 | `draw` slash · `flurry` slash×3, 각도를 조금씩 바꿔 · `step` dash → slash · `wound` slash → blood · `flash` line 4칸 · `read` guard · `petals` petals · `void` buff |
| 조선쌍칼 | `strike` slash×2 · `dance` whirl_small · `gale` whirl×2, 두 번째는 뒤집어 · `drain` slash → blood, 나에게 heal · `storm` slash×6, 각도를 섞어 · `rhythm` buff · `cross` arc×2, 하나는 `scale.y = -1` → blood · `finale` whirl과 petals, 나에게 heal |
| 큰 방패 | `bash` hit → stun · `taunt` taunt · `wall` guard · `quake` quake → debuff · `ward` 아군마다 guard · `fist` fist · `counter` guard, 되돌려준 적에게 hit · `unbroken` shield |
| 칼과 방패 | `slash` slash · `bash` hit → stun · `taunt` taunt · `charge` dash → stun · `resolve` buff와 guard · `stabs` thrust×3 · `riposte` guard, 되돌려준 적에게 hit · `crush` slash → debuff |
| 지팡이 | `fireball` bolt_fire → fire · `icebolt` bolt_ice → debuff · `thunder` thunder → stun · `frost_field` ice · `meteor` meteor · `stone` stone → debuff · `sea_of_fire` fire 4개를 대각선 한 칸 옆마다(5×5칸이 찬다) · `storm` thunder를 범위 안 대여섯 칸에 두 번 |
| 활 | `aimed` arrow · `rapid` arrow×3 · `barrage` arrow×8 · `pin` arrow → `status/root` · `rain` rain · `poison` arrow → poison · `hawkeye` buff · `heaven` line을 끌고 가는 arrow |
| 오브 | `inspire`, `tempo` 아군마다 buff · `weaken`, `rift` bolt_orb → 걸린 적마다 debuff · `miasma` bolt_orb → 닿은 자리와 네 귀퉁이에 venom_splash, 걸린 적마다 poison · `barrier` 아군마다 shield · `flow` 아군마다 mana · `nebula` 아군마다 buff와 heal |
| 염주 | `touch`, `chant`, `circle` 회복된 사람마다 heal · `diamond_fist` fist · `mercy` 나에게 revive, 회복된 사람마다 heal · `combo` fist×3 · `diamond_body` guard · `hundred_eight` whirl과 fist, 나에게 heal |

### 아이콘 16×16

- `item/<key>`, `item/hp_potion`, `item/mp_potion`, `item/gold`. 고급은 옥빛 테두리, 희귀는 금빛 테두리와 반짝임이 있다.
- 무기 54개는 모양이 무기를, 색이 재료를 뜻한다. 1단계 나무·무쇠, 2단계 청동·강철(술과 장식이 붙는다), 3단계 서리·먹구름(서릿발과 번개가 붙는다).
- `skill/<key>`. 바탕색이 무기마다 하나다. 언월도 빨강, 카타나 쪽빛, 쌍칼 주황, 큰 방패 잿빛, 칼과 방패 풀빛, 지팡이 보라, 활 옥빛, 오브 먹빛, 염주 나무색.
- 필살기 `skill/<무기>_ultimate`는 금테를 두르고 뒤에서 빛살이 뻗는다. 크기는 나머지와 같다. 언월도 금빛 검기를 두른 날, 카타나 두 동강 난 달, 쌍칼 부챗살처럼 펼친 칼, 큰 방패 갈라진 산, 칼과 방패 백마, 지팡이 구름에서 내리꽂는 기둥, 활 쏟아지는 화살, 오브 먹구름과 독비, 염주 손끝에 둘러싸인 금빛 손바닥.
- `ui/bag`, `ui/swap`, `ui/shop`, `ui/anvil`, `ui/report`, `ui/lock`, `ui/focus`(전념 표시).

### 상태 아이콘 10×10

`status/<kind>`. 이름은 `skills.json`의 `effects[].kind`와 같다. 지속 시간이 없는 `heal`, `mana`, `lifesteal`은 없다. `rain`은 `effects`가 아니라 `lasts_ms`가 있는 독의 비의 것이다.

### 오라

`public/art/aura/<이름>.png` 한 장에 그 오라의 장면이 왼쪽 위부터 차례로 들어 있다. 불꽃은 가장자리로 갈수록 진하고 안쪽 띠가 희게 빛나 색 하나를 곱해서는 나오지 않으므로 색마다 그린다.

| 이름 | 장수 | |
|---|---|---|
| `gray`, `green`, `blue`, `violet`, `orange`, `red`, `gold` | 12 | 금색에만 별이 반짝이고 불티가 두 배다 |
| `rainbow` | 60 | 불꽃은 12장마다, 색은 60장에 한 바퀴 돈다 |
| `black_100` ~ `black_300` | 12 | 25씩 커지는 아홉. 늘리지 않고 크기마다 그려 도트의 크기가 같다 |

- 한 장면은 90ms이고 마지막 장면은 처음으로 이어진다.
- 한 장면의 크기(`w`, `h`), 한 줄의 수(`columns`), 장수(`frames`), 발의 자리(`footX`, `footY`)는 `atlas.json`의 `auras`에 있다. 발은 칸의 아래 가운데다.
- 테두리는 그림으로 두지 않는다. 화면이 사람 그림의 윤곽을 따서 색을 입힌다. 비치는 점(구슬과 불씨의 빛)은 몸 안에 갇혔으면 몸으로 치고, 밖으로 새어 나왔으면 윤곽으로 치지 않는다.

### 그 밖

- `ui/shadow` 16×8, `ui/shadow#1` 22×10, `#2` 28×10, `#3` 34×12, `#4` 44×14, `#5` 56×16: 발밑 그림자. 몸의 폭에 맞춰 고른다. 기준점은 가운데이고 칸 아래 가운데에서 2픽셀 위에 놓는다.
- `ui/target` 20×12: 대상 표시. 발밑 그림자와 같은 자리에 깐다.
- `ui/chat_tail` 7×5: 말풍선 꼬리. 기준점은 위 가운데. 바탕 `#fbf5e3`, 테두리 `#1d1a26`이니 말풍선도 같은 색으로 한다.

## 고칠 때

색은 `palette.mjs`에만 있다(오라의 색만 `aura.mjs`에 있다). 그림은 `sprites/`에 글자 그림이나 작은 그리기 함수로 들어 있고, `sprites/index.mjs`가 이름을 붙인다.

- 바깥 땅: `sprites/realms/`의 바닥 `grounds.mjs`, 선 것과 상인의 옷 `stands.mjs`, 건물 `buildings.mjs`, 술 `fringe.mjs`.
- 몬스터: `sprites/monsters.mjs`와 `sprites/beasts/<구역>.mjs`. 우주의 것은 `beasts/space.mjs`에 있다.
- 사람: `sprites/heroes/<무기>.mjs`. 얼굴과 몸 틀은 `sprites/bodies.mjs`에 있어 여기를 고치면 아홉 명이 같이 바뀐다.
- 셋째 단계까지의 무기 아이콘은 `weapon-icons.mjs`, 그 위 단계의 무기와 갑옷과 장신구는 `gear/`, 스킬 아이콘은 `weapon-skills.mjs`, 상태는 `status.mjs`, 스킬 이펙트는 `skill-fx.mjs`.
- 필살기는 아이콘이 `ultimate-icons.mjs`, 이펙트가 `ultimate-fx.mjs`.
- 오라는 `aura.mjs`의 식으로 그린다. 이름이나 크기를 바꾸면 `src/game/aura.ts`의 단계와 맞춘다.
- 이펙트의 장수를 바꾸면 `build.mjs`의 `EFFECT_COUNTS`도 바꾼다.
