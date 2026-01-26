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

`shared/data`의 타일, 몬스터, 아이템, 스킬, 직업이나 무기, 지속 효과 중 그림이 없는 것이 있으면 오류로 끝난다.
아직 `shared/data`에 넣지 않은 데이터는 폴더를 `ART_DATA`로 넘기면 함께 검사한다. 예: `ART_DATA=/tmp/next/data node client/art/build.mjs`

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

- `player/<무기>/<down|up|side>/<0|1|2>`: 0은 서 있기, 1과 2는 걷기. 걸을 때 1 → 0 → 2 → 0 순서로 돌린다.
- `player/<무기>/attack/<down|up|side>`: 한 장. 높이는 24 그대로이고 무기가 나간 만큼 옆으로 넓다(16~32). 몸이 제자리에 오도록 `anchor.x`가 0.5가 아닌 것이 많으니 꼭 `anchor`대로 놓는다. 뒤집을 때도 그 기준점으로 뒤집으면 맞는다.
- `player/dead`: 무기에 상관없이 같다. 떠오르는 혼불이다.
- `side`는 왼쪽을 본다. 오른쪽은 `scale.x = -1`.
- `player/swordsman`, `player/mage`는 직업이 있던 때의 그림이다. 무기로 바꾼 뒤에는 `sprites/players.mjs`에서 지운다.

얼굴, 피부색, 몸 비율은 무기가 바뀌어도 같고 머리와 옷과 무기만 바뀐다. 1배에서는 머리 모양과 옷 색으로 알아보게 했다.

| 무기 | 머리 | 옷 | 든 것 |
|---|---|---|---|
| `glaive` | 붉은 상모를 단 전립 | 검은 전복, 붉은 소매 | 키만 한 언월도 |
| `katana` | 흰 머리띠, 높이 묶은 긴 머리 | 쪽빛 저고리, 흰 바지 | 붉은 칼집. 공격할 때만 뽑는다 |
| `twin_blades` | 쌍상투에 붉은 댕기 | 노란 저고리, 분홍 바지 | 양손에 짧은 칼 |
| `great_shield` | 뿔 달린 쇠투구 | 두꺼운 쇠 어깨 | 치우 얼굴 장방패, 건틀릿 |
| `sword_shield` | 뾰족한 투구 | 금빛 두정을 박은 푸른 갑옷 | 둥근 방패, 환도 |
| `staff` | 삿갓 | 보랏빛 두루마기 | 불씨를 단 지팡이 |
| `bow` | 꿩 깃을 꽂은 털모자 | 물방울무늬 옥빛 저고리 | 활, 등에 화살통 |
| `orb` | 금관, 긴 머리 | 하늘빛 예복 | 떠다니는 보랏빛 구슬 |
| `beads` | 민머리 | 잿빛 승복에 주황 가사 | 목에 건 옥빛 염주, 맨주먹 |

### 몬스터

`monster/<key>/<0|1>`, `boss/ashen_imugi/<0|1>`. 두 장을 번갈아 보여준다. 모두 왼쪽을 본다.

### 이펙트

기준점은 가운데. `levelup`, `thunder`, `stone`, `revive`만 아래 가운데다. 실제 범위와 크기가 맞으니 늘리지 않고 그대로 쓴다.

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
| 활 | `aimed` arrow · `rapid` arrow×3 · `pierce` arrow가 여섯 칸 끝까지 · `pin` arrow → `status/root` · `rain` rain · `poison` arrow → poison · `hawkeye` buff · `heaven` line을 끌고 가는 arrow |
| 오브 | `inspire`, `tempo` 아군마다 buff · `weaken`, `rift`, `gaze` bolt_orb → 걸린 적마다 debuff · `barrier` 아군마다 shield · `flow` 아군마다 mana · `nebula` 아군마다 buff와 heal |
| 염주 | `touch`, `chant`, `circle` 회복된 사람마다 heal · `diamond_fist` fist · `mercy` 나에게 revive, 회복된 사람마다 heal · `combo` fist×3 · `diamond_body` guard · `hundred_eight` whirl과 fist, 나에게 heal |

### 아이콘 16×16

- `item/<key>`, `item/hp_potion`, `item/mp_potion`, `item/gold`. 고급은 옥빛 테두리, 희귀는 금빛 테두리와 반짝임이 있다.
- 무기 54개는 모양이 무기를, 색이 재료를 뜻한다. 1단계 나무·무쇠, 2단계 청동·강철(술과 장식이 붙는다), 3단계 서리·먹구름(서릿발과 번개가 붙는다).
- `skill/<key>`. 바탕색이 무기마다 하나다. 언월도 빨강, 카타나 쪽빛, 쌍칼 주황, 큰 방패 잿빛, 칼과 방패 풀빛, 지팡이 보라, 활 옥빛, 오브 먹빛, 염주 나무색.
- `ui/bag`, `ui/swap`, `ui/shop`, `ui/anvil`, `ui/report`, `ui/lock`, `ui/focus`(전념 표시).

### 상태 아이콘 10×10

`status/<kind>`. 이름은 `skills.json`의 `effects[].kind`와 같다. 지속 시간이 없는 `heal`, `mana`, `lifesteal`은 없다.

### 그 밖

- `ui/shadow` 16×8: 발밑 그림자. 기준점은 가운데이고 칸 아래 가운데에서 2픽셀 위에 놓는다.
- `ui/target` 20×12: 대상 표시. 발밑 그림자와 같은 자리에 깐다.
- `ui/chat_tail` 7×5: 말풍선 꼬리. 기준점은 위 가운데. 바탕 `#fbf5e3`, 테두리 `#1d1a26`이니 말풍선도 같은 색으로 한다.

## 고칠 때

색은 `palette.mjs`에만 있다. 그림은 `sprites/`에 글자 그림이나 작은 그리기 함수로 들어 있고, `sprites/index.mjs`가 이름을 붙인다.

- 사람: `sprites/heroes/<무기>.mjs`. 얼굴과 몸 틀은 `sprites/bodies.mjs`에 있어 여기를 고치면 아홉 명이 같이 바뀐다.
- 무기 아이콘은 `weapon-icons.mjs`, 스킬 아이콘은 `weapon-skills.mjs`, 상태는 `status.mjs`, 스킬 이펙트는 `skill-fx.mjs`.
- 이펙트의 장수를 바꾸면 `build.mjs`의 `EFFECT_COUNTS`도 바꾼다.
