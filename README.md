<div align="center">

# 도트 육성 RPG <sub>(가제)</sub>

**링크를 누르면 바로 들어가서, 모든 접속자가 한 맵에서 함께 사냥하는 웹 도트 RPG**

![Rust](https://img.shields.io/badge/server-Rust%20%2B%20Tokio-b7410e?logo=rust&logoColor=white)
![PixiJS](https://img.shields.io/badge/client-TypeScript%20%2B%20PixiJS%20v8-3178c6?logo=typescript&logoColor=white)
![WebTransport](https://img.shields.io/badge/net-WebTransport%20%2F%20WebSocket-5b4b8a)
![PostgreSQL](https://img.shields.io/badge/db-PostgreSQL-4169e1?logo=postgresql&logoColor=white)

<img src="docs/images/boss.gif" width="800" alt="아홉 명이 함께 잿빛 이무기와 싸우는 화면">

광고와 결제가 없는 비영리 게임이다. 설치도 가입도 없이 닉네임과 겉모습, 무기만 고르면 시작한다.

[실행하기](#처음부터-실행하기) · [땅](#땅) · [환생](#환생) · [강화](#강화) · [겉모습](#겉모습) · [무기](#무기-9종) · [몬스터](#몬스터) · [조작](#조작) · [구조](#구조) · [문서](#문서)

<table>
<tr>
<td align="center" width="16%"><b>9</b><br><sub>무기</sub></td>
<td align="center" width="16%"><b>90</b><br><sub>스킬과 필살기</sub></td>
<td align="center" width="16%"><b>53</b><br><sub>몬스터</sub></td>
<td align="center" width="16%"><b>176</b><br><sub>장비</sub></td>
<td align="center" width="16%"><b>16</b><br><sub>사냥터</sub></td>
<td align="center" width="16%"><b>1152×960</b><br><sub>칸짜리 맵 하나</sub></td>
</tr>
</table>

</div>

## 어떤 게임인가

- **맵 하나, 모두 함께.** 채널도 방도 없다. 1152×960칸 맵 하나에서 만난다. 둘이 함께 잡으면 보상을 두 배로 쳐서 나누므로 대개 혼자보다 더 번다.
- **걸어서 이어지는 여섯 땅.** 한가운데의 초보자 마을과 사냥터에서 30레벨까지 크고, 사방으로 동양, 서양, 천국과 극락, 두 지옥이 붙어 있고, 그 바깥은 모두 우주다. 바깥 땅에는 땅마다 전설 속의 것들이 살고, 땅마다 따로 나오는 장비가 있다.
- **내가 고른 모습 그대로.** 인종(인간, 엘프, 오크), 성별, 머리, 옷을 골라 만든다. 무기를 바꿔 들어도 같은 사람이고, 낀 갑옷과 장신구가 몸에 그대로 보인다. 끝 단계의 장비는 날개, 검은 불꽃, 일식 후광을 두른다.
- **무기가 곧 직업.** 무기 9종을 언제든 바꿔 들 수 있고, 예비 무기를 하나 지녀 싸우다가 숫자 키로 바꿔 든다.
- **한 우물을 파면 전념.** 레벨 구간(5\~10, 10\~20, 20\~30)을 한 무기로만 싸워 끝내면 스킬이 하나 더 열리고 그 무기의 스킬이 모두 강해진다.
- **끝이 없는 환생.** 30레벨이 되면 1레벨로 돌아가는 대신 무기 칸, 스킬 재사용, 공격력, 이동 속도(네 배까지) 가운데 하나를 영영 얻는다. 최대 체력과 방어력도 10%씩, 최대 마력도 2%씩(두 배까지) 올라 더 먼 땅으로 나아간다. 전념과 장비는 그대로 남고, 횟수에는 제한이 없다. 거듭할수록 몸을 두른 테두리와 오라가 회색에서 금색, 무지개, 검은 불꽃으로 바뀐다.
- **화면을 쓸어버리는 필살기.** 환생하며 한 무기의 전념 여섯을 채우면 열린다. 근접은 체력을 10%까지 내던져 보이는 몬스터를 한 번에 베고, 칼과 방패는 빛의 십자로 화면을 가르고, 오브는 10초 동안 독의 비를 내린다.
- **무기마다 이동 스킬.** `Z`를 누르면 바라보는 쪽으로 서너 칸을 한 번에 간다. 지팡이는 여섯 칸을 건너뛰고, 활은 몬스터를 본 채 뒤로 물러난다.
- **30분마다 보스.** 잿빛 이무기의 체력은 모인 사람에 맞춰 늘어난다. 붉은 바닥을 보고 피한다.
- **장비와 강화.** 몬스터가 떨어뜨린 장비를 대장간에서 +999까지 강화한다. 실패해도 장비는 그대로다. +10까지는 강화할 때마다 손에 든 무기의 테두리 색이 바뀌고, +100부터는 백마다 무기에 오라가 붙는다.
- **가입은 나중에.** 게스트로 하다가 아이디와 비밀번호만 정하면 하던 캐릭터를 어디서나 이어서 한다.

| 처음 화면 | 마을 |
|:---:|:---:|
| <img src="docs/images/title.png" width="420" alt="닉네임을 적고 인종, 성별, 머리, 옷과 무기를 고르는 처음 화면"> | <img src="docs/images/town.png" width="420" alt="마을 광장에 모여 이야기하는, 생김새와 옷이 저마다 다른 아홉 사람"> |
| **사냥터** | **대장간** |
| <img src="docs/images/hunt.png" width="420" alt="초급 사냥터에서 칼과 방패를 든 엘프와 활을 든 엘프가 솔방울 두꺼비를 사냥하는 화면"> | <img src="docs/images/smith.png" width="420" alt="카타나를 +9로 강화하는 대장간 창"> |
| **동양 사신의 산** | **동양지옥 황천길** |
| <img src="docs/images/guardians.png" width="420" alt="동양 장비를 갖춘 네 사람이 사신의 산에서 청룡 무리, 주작과 싸우는 화면"> | <img src="docs/images/underworld.png" width="420" alt="무지개 오라를 두른 조선쌍칼이 저승사자 무리를 베는 화면"> |
| **천국 구름 들판** | **우주 끝 잠든 도시** |
| <img src="docs/images/heaven.png" width="420" alt="날개 달린 천국 장비를 입은 지팡이가 구름 들판에서 불을 터뜨리고 나팔 천사 둘이 다가오는 화면"> | <img src="docs/images/space.png" width="420" alt="환생 1,000번의 칼과 방패가 필살기 천광십자로 화면의 몬스터를 모두 가르는 화면"> |

## 땅

<div align="center">
<img src="docs/images/world.png" width="640" alt="게임 안의 지도. 한가운데가 초보자 마을, 오른쪽이 동양, 왼쪽이 서양, 위가 천국과 극락, 아래가 두 지옥이고 바깥은 모두 우주다">
</div>

| 땅 | 사냥터와 권하는 레벨, 환생 횟수 | 나오는 장비 |
|---|---|---|
| 초보자(가운데) | 초급 1\~10레벨 → 중급 11\~20레벨 → 고급 21\~30레벨 | 1\~3단계 |
| 동양(오른쪽) | 대숲 2번 → 옛 절터 3번 → 사신의 산 5번 | 4단계 |
| 서양(왼쪽) | 황금 들판 8번 → 무너진 성터 12번 → 용의 바위산 17번 | 5단계 |
| 천국과 극락(위) | 구름 들판 22번 → 연꽃 뜰 28번 | 6단계 |
| 두 지옥(아래) | 불타는 땅 35번 → 황천길 70번 | 7단계 |
| 우주(바깥 전부) | 별가루 벌판 200번 → 일그러진 땅 300번 → 잠든 도시 400번 | 8단계 |

- 첫 30레벨은 가운데 땅만으로 큰다. 바깥 땅은 환생으로 강해지며 나아간다.
- 횟수는 혼자 갈 때 권하는 것이고 막지는 않는다. 여럿이면 더 일찍 간다.
- 우주 말고는 땅마다 안전지대가 있다. 한 번 걸어가 본 안전지대끼리는 지도(`M`)에서 눌러 바로 이동한다.

## 환생

<div align="center">
<img src="docs/images/auras.gif" width="800" alt="환생 5번, 35번, 40번, 70번, 100번, 200번, 500번, 1,000번의 테두리와 오라를 나란히 둔 화면">
</div>

30레벨에서 1레벨로 돌아가는 대신 하나를 골라 영영 지닌다. 무엇을 고르든 최대 체력과 방어력이 10%씩 오르고, 최대 마력은 2%씩 두 배가 될 때까지 오른다.

| 고르는 것 | 한 번에 | 끝 |
|---|---|---|
| 무기 칸 | 무기 칸 하나, 함께 전념할 수 있는 무기 하나 | 7번 |
| 스킬 재사용 | 한 무기의 스킬을 1초 빨리 다시 쓴다 | 0초가 될 때까지 |
| 공격력 | 한 무기의 공격력 +10% | 없음 |
| 이동 속도 | 한 칸 0.3초 → 0.2 → 0.15 → 0.1 → 0.075초 | 4번(네 배) |

30레벨이면 사냥터 한가운데서도 `O`로 바로 환생한다. 끼던 장비는 벗겨지지 않고 1레벨이 그대로 끼며, 어디서 했든 초보자 마을에서 다시 시작한다.

| 환생한 횟수 | 모습 |
|---|---|
| 5\~35번 | 5번마다 회색, 초록, 파랑, 보라, 주황, 빨강, 금색 테두리 |
| 40\~70번 | 5번마다 같은 차례로 타오르는 오라 |
| 100번 | 무지개 오라 |
| 200번부터 | 검은 오라. 100번마다 커져 1,000번에 세 배가 된다 |

## 강화

<div align="center">
<img src="docs/images/enhance.gif" width="800" alt="첫 줄은 +1부터 +10까지 칼의 테두리 색이 저마다 다른 조선쌍칼 열 명, 둘째 줄은 +100부터 +999까지 칼에 색이 다른 오라가 번지는 열 명, 셋째 줄은 생김새가 저마다 다른 아홉 사람이 +999 무기를 하나씩 든 모습">
</div>

대장간에서 골드로 장비를 +999까지 올린다. 실패하면 골드만 잃고 장비는 그대로다. 강화 하나에 능력치가 기본값의 8%씩 붙고, 손에 든 무기는 올릴수록 테두리와 오라가 달라진다. 남의 화면에도 그대로 보인다.

<table>
<tr>
<td valign="top">

| 강화 | 손에 든 무기의 모습 |
|---|---|
| +1\~+10 | 한 번 올릴 때마다 테두리 색이 바뀐다.<br>회색, 초록, 청록, 파랑, 보라, 분홍, 주황, 빨강, 금색, 무지개 |
| +100\~+700 | 백마다 회색, 초록, 파랑, 보라, 주황, 빨강, 금색 오라 |
| +800 | 무지개 오라 |
| +900 | 검은 오라. 안쪽은 보랏빛 |
| +999 | 더 넓은 검은 오라. 안쪽과 불티가 금빛 |

| 지금 수치 | 다음 강화가 성공할 확률 |
|---|---|
| +0\~+2 | 100% |
| +3\~+8 | 80, 70, 60, 45, 35, 25% |
| +9부터 | 15% |

</td>
<td valign="top" align="center" width="330"><img src="docs/images/bag.png" width="316" alt="가방 창. 강화 수치마다 칸 안쪽 테두리의 색이 다르고 +100부터는 칸 둘레에 빛이 번진다"><br><sub>가방의 칸도 같은 색으로 빛난다</sub></td>
</tr>
</table>

## 겉모습

<div align="center">
<img src="docs/images/looks/races.png" width="552" alt="왼쪽부터 인간 남자와 여자, 엘프 남자와 여자, 오크 남자와 여자">
</div>

캐릭터를 만들 때 인종(인간, 엘프, 오크), 성별, 머리 모양 16가지, 머리 색 8가지, 옷 2가지(저고리, 두루마기), 옷 색 10가지를 고른다. 모두 처음부터 열려 있다. 보이는 것뿐이라 능력치도, 들 수 있는 무기도 달라지지 않는다.

- 무기를 바꿔 들어도 같은 사람이다. 손에 든 것만 바뀐다.
- 만든 뒤에도 `L`을 눌러 언제 어디서나 값 없이 바꾼다. 바꾸는 순간 남의 화면에도 보인다.

<div align="center">
<img src="docs/images/looks/hairs.png" width="728" alt="머리 모양 열여섯. 짧은 머리, 단발, 긴 머리, 묶은 머리, 땋은 머리, 올림머리, 상투, 민머리, 머리띠, 도사 머리, 갓, 두건과 복면, 장수 두건, 뿔 투구, 십자 투구, 꼬깔모자">
<br><sub>머리 모양 16가지. 갓, 두건, 투구, 꼬깔모자도 머리로 고른다</sub>
<br><br>
<img src="docs/images/looks/hair-colors.png" width="664" alt="머리 색 여덟. 검정, 갈색, 연갈색, 금색, 붉은색, 흰색, 보라, 쪽빛">
<br><sub>머리 색 8가지</sub>
<br><br>
<img src="docs/images/looks/outfits.png" width="824" alt="윗줄은 저고리, 아랫줄은 두루마기를 열 가지 옷 색으로 입은 모습">
<br><sub>윗줄 저고리, 아랫줄 두루마기. 옷 색 10가지</sub>
<br><br>
<img src="docs/images/look-window.png" width="316" alt="게임 안의 겉모습 창. 일식 갑옷을 입은 내 캐릭터의 앞, 옆, 뒤 모습 아래로 인종, 성별, 머리, 머리 색, 옷, 옷 색을 고르는 단추가 있다">
<br><sub>게임 안의 겉모습 창(<code>L</code>). 낀 장비를 입은 채로 보여 준다</sub>
</div>

### 장비도 보인다

<div align="center">
<img src="docs/images/gear/climb.png" width="708" alt="같은 사람이 처음 옷에서 1단계부터 8단계까지 갑옷, 장신구, 카타나를 갖춰 가는 아홉 모습. 6단계에는 날개와 빛무리, 7단계에는 검은 불꽃, 8단계에는 머리 뒤에 일식이 생긴다">
<br><sub>처음 옷에서 8단계까지. 같은 사람이 장비만 바꿨다</sub>
</div>

낀 장비는 몸에 그대로 보이고 남의 화면에도 그렇게 보인다. 끼거나 벗는 순간 바뀐다.

| 부위 | 보이는 모습 |
|---|---|
| 무기 | 종류의 생김새는 그대로고, 단계가 오를수록 날과 자루의 색, 장식이 달라진다 |
| 갑옷 16종 | 옷이 그 갑옷으로 바뀐다. 고른 옷 색은 띠나 옷단 같은 강조하는 색으로 남아 누구인지 알아본다. 벗으면 고른 옷으로 돌아온다 |
| 장신구 16종 | 낮은 단계는 작게 달리고, 6단계부터는 머리 위에 떠서 빛난다 |

<div align="center">
<img src="docs/images/gear/armors.png" width="744" alt="같은 사람이 갑옷 열여섯 벌을 입은 모습. 윗줄은 무명옷, 누빔옷, 가죽 갑옷, 비늘 갑옷, 솜털 갑옷, 칠흑 갑옷, 옥편 갑옷, 청룡 갑옷, 아랫줄은 사슬 갑옷, 기사 갑옷, 날개옷, 금련 갑옷, 흑염 갑옷, 저승 도포, 별가루 망토, 일식 갑옷">
<br><sub>갑옷 16벌. 윗줄이 1~4단계, 아랫줄이 5~8단계</sub>
<br><br>
<img src="docs/images/gear/armor-colors.png" width="720" alt="가죽 갑옷, 기사 갑옷, 일식 갑옷을 옷 색 쪽빛, 붉은빛, 비취색으로 입은 모습. 띠와 옷단의 색이 옷 색을 따른다">
<br><sub>같은 갑옷도 고른 옷 색에 따라 강조하는 색이 다르다. 왼쪽부터 가죽 갑옷, 기사 갑옷, 일식 갑옷을 쪽빛, 붉은빛, 비취색으로</sub>
<br><br>
<img src="docs/images/gear/weapons.png" width="760" alt="위부터 카타나, 지팡이, 칼과 방패의 1단계부터 8단계까지. 단계가 오를수록 색과 장식이 화려해진다">
<br><sub>위부터 카타나, 지팡이, 칼과 방패의 1~8단계</sub>
</div>

끝 세 단계는 몸 밖으로 나가는 것을 두른다.

<div align="center">
<img src="docs/images/gear/endgame.png" width="792" alt="끝 세 단계의 장비를 다 갖춘 여섯 사람의 앞모습과 뒷모습. 왼쪽 둘은 날개와 빛무리의 천국 장비, 가운데 둘은 검은 불꽃과 도깨비불의 지옥 장비, 오른쪽 둘은 일식 후광과 별빛의 우주 장비">
</div>

| 단계 | 땅 | 갑옷과 장신구 |
|---|---|---|
| 6단계 | 천국과 극락 | 날개옷과 금련 갑옷의 날개와 빛무리, 머리 위에 뜬 천사의 깃과 연꽃 등잔 |
| 7단계 | 두 지옥 | 흑염 갑옷의 검은 불꽃, 저승 도포 곁을 도는 도깨비불, 켈베로스 목걸이와 여우 구슬 |
| 8단계 | 우주 | 별이 박힌 별가루 망토, 머리 뒤에 일식이 뜨는 일식 갑옷, 일식 반지와 르뤼에 석판 |

겉모습의 규칙은 [게임 규칙](docs/game-rules.md)의 "겉모습"에 있다.

## 무기 9종

<table>
<tr>
<td align="center" width="33%"><img src="docs/images/weapons/glaive.png" width="76" alt="언월도"><br><b>언월도</b> · 근거리<br><sub>긴 자루로 두 칸 앞까지 넓게 벤다</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/katana.png" width="76" alt="카타나"><br><b>카타나</b> · 근거리<br><sub>한 마리를 빠르고 날카롭게 벤다</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/twin_blades.png" width="76" alt="조선쌍칼"><br><b>조선쌍칼</b> · 근거리<br><sub>쉬지 않고 베며 체력을 빼앗는다</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/images/weapons/great_shield.png" width="76" alt="큰 방패"><br><b>큰 방패</b> · 탱커<br><sub>방패와 주먹만으로 앞에서 버틴다</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/sword_shield.png" width="76" alt="칼과 방패"><br><b>칼과 방패</b> · 탱커<br><sub>막고 때리는 균형 잡힌 전사</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/staff.png" width="76" alt="지팡이"><br><b>지팡이</b> · 원거리<br><sub>불, 얼음, 번개로 여럿을 공격한다</sub></td>
</tr>
<tr>
<td align="center" width="33%"><img src="docs/images/weapons/bow.png" width="76" alt="활"><br><b>활</b> · 원거리<br><sub>가장 먼 곳에서 한 마리를 노린다</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/orb.png" width="76" alt="오브"><br><b>오브</b> · 원거리<br><sub>아군을 강하게, 적을 약하게 한다. 피해는 독으로만 준다</sub></td>
<td align="center" width="33%"><img src="docs/images/weapons/beads.png" width="76" alt="염주"><br><b>염주</b> · 원거리<br><sub>붙어서 주먹으로 싸우며 치유한다</sub></td>
</tr>
</table>

그림은 같은 사람이 1단계 무기를 하나씩 든 모습이다. 무기를 바꿔 들어도 사람은 그대로고 손에 든 것만 바뀐다.

무기마다 스킬 8개와 필살기 하나, 이동 스킬 하나가 있다. 2개와 이동 스킬로 시작해 10, 20, 30레벨에 하나씩, 전념 셋까지 하나씩 더 열리고, 전념 여섯에 필살기가 열린다. 지팡이, 오브, 염주의 스킬은 가까운 몬스터를 저절로 고르고, 나머지 무기는 바라보는 쪽으로 쓴다. 맞힐 몬스터가 없어도 스킬은 바라보는 쪽으로 나간다. 자세한 것은 [무기 문서](docs/weapons.md)에 있다.

| 무기 | 이동 스킬(`Z`) | 필살기(`G`) |
|---|---|---|
| 언월도 | 질풍보 · 앞으로 4칸 | 천지개벽 · 보이는 모든 적을 벤다 |
| 카타나 | 축지 · 앞으로 5칸 | 천하일섬 · 보이는 모든 적을 한 번에 벤다 |
| 조선쌍칼 | 제비넘기 · 앞으로 3칸, 4초마다 | 천검난무 · 보이는 모든 적을 난도질한다 |
| 큰 방패 | 진격 · 앞으로 3칸 | 태산붕괴 · 땅을 무너뜨려 보이는 모든 적을 친다 |
| 칼과 방패 | 전진 · 앞으로 4칸 | 천광십자 · 빛의 십자로 보이는 모든 적을 가른다 |
| 지팡이 | 점멸 · 앞으로 6칸 | 천벌 · 대상 둘레 여덟 칸에 벼락을 쏟는다 |
| 활 | 물러서기 · 본 채 뒤로 4칸 | 만천화우 · 대상 둘레 여덟 칸에 화살을 쏟아붓는다 |
| 오브 | 안개 걸음 · 앞으로 5칸 | 독의 비 · 10초 동안 나를 따라다니며 내린다 |
| 염주 | 구름 걸음 · 앞으로 5칸 | 천수관음 · 하늘을 덮는 손바닥으로 둘레 여덟 칸을 내려친다 |

근접과 탱커의 필살기는 체력을 10%까지 내던져 쓴다. 이동 스킬은 벽 앞에서 멈추고, 한 칸도 갈 수 없으면 쓰이지 않는다.

## 몬스터

| 사냥터 | | | |
|:---:|:---:|:---:|:---:|
| 초급 1\~10 | <img src="docs/images/monsters/ink_rabbit.png" alt=""><br>먹물 토끼 Lv.2 | <img src="docs/images/monsters/acorn_squirrel.png" alt=""><br>도토리 다람쥐 Lv.5 | <img src="docs/images/monsters/pinecone_toad.png" alt=""><br>솔방울 두꺼비 Lv.8 |
| 중급 11\~20 | <img src="docs/images/monsters/bramble_boar.png" alt=""><br>덤불 멧돼지 Lv.12 | <img src="docs/images/monsters/reed_wolf.png" alt=""><br>갈대 늑대 Lv.15 | <img src="docs/images/monsters/cairn_turtle.png" alt=""><br>돌탑 거북 Lv.18 |
| 고급 21\~30 | <img src="docs/images/monsters/frost_fox.png" alt=""><br>서리 여우 Lv.22 | <img src="docs/images/monsters/storm_bear.png" alt=""><br>먹구름 곰 Lv.25 | <img src="docs/images/monsters/ebony_tiger.png" alt=""><br>칠흑 범 Lv.28 |

<div align="center">
<img src="docs/images/monsters/ashen_imugi.png" alt=""><br>
<b>잿빛 이무기</b> · 보스, 20레벨 이상 추천
</div>

맵에는 몬스터가 모두 12,710마리 산다. 바깥 땅에는 43종이 살고, 우주의 것들은 캐릭터의 서너 배 크기다. 모두 30레벨이고, 얼마나 센지는 권하는 환생 횟수로 안다. 아래는 그 가운데 몇이다. 자세한 숫자는 [게임 규칙](docs/game-rules.md)에 있다.

| 땅 | | | | |
|:---:|:---:|:---:|:---:|:---:|
| 동양<br><sub>환생 2\~5</sub> | <img src="docs/images/monsters/three_legged_crow.png" alt=""><br>삼족오 | <img src="docs/images/monsters/haetae.png" alt=""><br>해태 | <img src="docs/images/monsters/white_tiger.png" alt=""><br>백호 | <img src="docs/images/monsters/azure_dragon.png" alt=""><br>청룡 |
| 서양<br><sub>환생 8\~17</sub> | <img src="docs/images/monsters/unicorn.png" alt=""><br>유니콘 | <img src="docs/images/monsters/griffin.png" alt=""><br>그리핀 | <img src="docs/images/monsters/chimera.png" alt=""><br>키메라 | <img src="docs/images/monsters/hydra.png" alt=""><br>히드라 |
| 천국<br><sub>환생 22</sub> | <img src="docs/images/monsters/pegasus.png" alt=""><br>페가수스 | <img src="docs/images/monsters/trumpet_angel.png" alt=""><br>나팔 천사 | <img src="docs/images/monsters/guardian_angel.png" alt=""><br>파수 천사 | <img src="docs/images/monsters/wheel_angel.png" alt=""><br>바퀴 천사 |
| 극락<br><sub>환생 28</sub> | <img src="docs/images/monsters/cloud_maiden.png" alt=""><br>선녀 | <img src="docs/images/monsters/cloud_soldier.png" alt=""><br>구름 무사 | <img src="docs/images/monsters/kalavinka.png" alt=""><br>가릉빈가 | <img src="docs/images/monsters/jade_pagoda.png" alt=""><br>옥돌탑지기 |
| 서양지옥<br><sub>환생 35</sub> | <img src="docs/images/monsters/imp.png" alt=""><br>꼬마 악마 | <img src="docs/images/monsters/horned_devil.png" alt=""><br>뿔 악마 | <img src="docs/images/monsters/cerberus.png" alt=""><br>켈베로스 | |
| 동양지옥<br><sub>환생 70</sub> | <img src="docs/images/monsters/road_goblin.png" alt=""><br>등불 도깨비 | <img src="docs/images/monsters/hungry_ghost.png" alt=""><br>아귀 | <img src="docs/images/monsters/death_messenger.png" alt=""><br>저승사자 | <img src="docs/images/monsters/nine_tailed_fox.png" alt=""><br>구미호 |
| 우주<br><sub>환생 200\~400</sub> | <img src="docs/images/monsters/void_stalker.png" alt=""><br>외계 포식자 | <img src="docs/images/monsters/mi_go.png" alt=""><br>미고 | <img src="docs/images/monsters/rahu.png" alt=""><br>라후 | <img src="docs/images/monsters/rlyeh_sleeper.png" alt=""><br>르뤼에의 권속 |

## 조작

| 키 | 하는 일 | 키 | 하는 일 |
|:---:|---|:---:|---|
| 방향키 | 걷기 | `X` `C` | 체력 물약, 마력 물약 |
| `Space` | 공격(누르고 있기) | `I` | 가방 |
| `Q W E R` `A S D F` | 스킬 여덟. 지팡이, 오브, 염주 말고는 바라보는 쪽으로 쓴다 | `T` | 안전지대에서 상점과 대장간 |
| `G` | 필살기 | `O` | 환생 |
| `1` `2` `3`… | 그 자리의 무기 들기. 환생해서 무기 칸을 늘리면 `3`부터도 쓴다 | `P` | 내 계정 |
| `Tab` | 대상 고르기 | `Enter` | 대화 |
| `Esc` | 창 닫기, 대상 풀기 | `M` | 지도. 땅마다 권하는 환생 횟수. 안전지대에서는 가 본 안전지대로 바로 이동 |
| `H` | 도움말 | `Z` | 이동 스킬. 바라보는 쪽으로 몇 칸을 한 번에 간다(활은 뒤로) |
| `L` | 겉모습 바꾸기 | | |

## 구조

```mermaid
flowchart LR
  B["브라우저<br/>PixiJS v8 화면, DOM HUD"] <-->|"WebTransport<br/>안 되면 WebSocket"| N["접속 작업<br/>Tokio"]
  subgraph S["서버 프로세스 하나"]
    N <-->|명령 · 프레임| L["게임 루프<br/>전용 스레드, 초당 10번"]
    L -->|30초마다 변경분| W["저장 작업"]
    A["HTTP API<br/>게스트, 로그인, 운영"]
  end
  B --> A
  W --> D[("PostgreSQL")]
  A --> D
```

- 모든 판정은 서버의 게임 루프에서만 한다. 규칙을 담은 `crates/world`는 시계, 네트워크, DB를 쓰지 않아 시험에서 그대로 재현된다.
- 맵과 수치는 `shared/`의 같은 파일을 서버와 브라우저가 함께 읽는다.
- 그림은 모두 코드로 직접 그린 도트다(`client/art`).

| 경로 | 내용 |
|---|---|
| `crates/world` | 맵, 시야, 이동, 전투 등 게임 규칙 |
| `crates/server` | 접속, 게임 루프, HTTP API, 저장 |
| `crates/protocol` | 바이너리 메시지 |
| `crates/loadbot` | 봇 1,000개 부하 시험 |
| `client` | 브라우저 화면 ([README](client/README.md)) |
| `shared` | 맵, 게임 수치, 프로토콜 예시 |

### 봇 1,000개를 붙였을 때

게임 루프는 100ms마다 한 번 돈다. 같은 컴퓨터에서 서버와 봇을 1~2분씩 돌려, 한 번에 걸린 시간을 쟀다. 여러 번 잰 것은 나쁜 쪽을 적었다.

| 상황 | 보통(p50) | 느린 1%(p99) |
|---|---:|---:|
| 바깥 땅에 흩어져 사냥 | 8.3ms | 19.7ms |
| 모두 마을에 모임 | 14.0ms | 20.0ms |
| 모두 보스 하나를 때림 | 10.0ms | 38.3ms |

끊김과 저장 실패는 없었다. 화면이 꺼진 맥에서 잰 값이라, 앞서 같은 맥에서 잰 값(사냥 3.2ms)보다 두세 배 길다. 맵을 넓히기 전의 서버와 번갈아 재면 차이는 5% 안쪽이다. 실제 인터넷에서는 아직 재지 않았다. 재는 법과 전체 결과는 [관문 기록](docs/gates.md)에 있다.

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
| `cargo run --release -p world --bin genmap` | `shared/map.bin`을 다시 만든다. 뒤에 파일 이름을 적으면 거기에 쓴다. 땅의 글자 그림은 `crates/world/src/bin/genmap`에 있다 |
| `cargo run --release -p world --example balance` | 무기마다 30레벨까지 걸리는 시간, 둘이 함께일 때의 벌이, 보스를 잡는 시간을 잰다. 다 재는 데 몇 분에서 20분쯤 걸리고, 뒤에 `solo 1`을 적으면 혼자 크는 것만 한 판씩 잰다 |
| `cargo run --release -p world --example tick_bench` | 1,000명이 있을 때 틱 하나에 걸리는 시간을 잰다 |
| `node client/art/build.mjs` | 그림을 다시 만든다 |
| `UPDATE_VECTORS=1 cargo test -p protocol` | 프로토콜 예시 `shared/protocol-vectors.json`을 다시 만든다 |
| `scripts/backup.sh`, `scripts/restore.sh` | DB 백업과 복원 |

## 문서

| 문서 | 내용 |
|---|---|
| [게임 규칙](docs/game-rules.md) | 맵, 성장, 전투, 몬스터, 보스, 환생 |
| [무기](docs/weapons.md) | 무기, 스킬, 전념, 필살기, 보상 나누기 |
| [전투와 저장 규약](docs/combat.md) | 서버와 브라우저가 주고받는 것 |
| [구조](docs/architecture.md) | 접속 순서, HTTP API, 저장 |
| [계정](docs/accounts.md) | 가입, 첫 안내, 신고와 차단, 운영자 |
| [기획 기록](docs/planning-log.md) | 무엇을 왜 정했는지 |
| [관문 기록](docs/gates.md) | 부하 시험 결과와 남은 관문 |
| [에셋](docs/assets.md) | 그림과 글꼴의 라이선스 |

글꼴은 [Galmuri11](https://github.com/quiple/galmuri)(SIL OFL 1.1)이다.
