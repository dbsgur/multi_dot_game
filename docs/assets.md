# 에셋과 라이선스

확인일: 2026-12-28. 각 링크의 페이지에서 확인한 내용만 적었고, 확인하지 못한 것은 "미확인"이다. 후보는 아직 내려받거나 게임에 넣지 않았다(압축 파일 속 라이선스 파일은 미확인).

## 지금 쓰는 에셋

| 에셋 | 라이선스 | 비고 |
|---|---|---|
| `client/art`의 자체 생성 도트 그림 | 프로젝트 자체 제작물 | 코드로 직접 그려 외부 표기 의무 없음. `client/art/build.mjs`가 생성. 나중에 더한 필살기 아이콘 9개와 독의 비 상태 아이콘, 환생의 오라 17장(`client/public/art/aura`), 바깥 땅의 장비 아이콘 110개도 같은 방식이다. 외부 그림은 하나도 쓰지 않는다 |
| [Galmuri 글꼴](https://github.com/quiple/galmuri) (npm `galmuri`) | SIL OFL 1.1 | 상업 이용·수정·웹 게임 동봉 가능. 글꼴만 따로 판매 금지, 저작권·라이선스 전문을 함께 배포, 수정본도 OFL 유지. 저장소의 라이선스에는 예약 글꼴 이름(RFN)이 없지만 npm 패키지의 `galmuri.css`에는 있다고 적혀 있어, 서브셋을 만들지 않고 원본 woff2를 그대로 쓴다. AI·NFT 조항은 OFL에 없음 |

Galmuri 표기문(배포본에 [OFL 전문](https://github.com/quiple/galmuri/blob/main/ofl.md)도 함께 넣는다):

> Galmuri — Copyright © 2019–2025 Lee Minseo (quiple@quiple.dev). Licensed under the SIL Open Font License, Version 1.1.

## 그림 후보 (16×16 탑다운, 모두 무료 또는 원하는 만큼 지불)

| 후보 | 라이선스 / 상업 / 수정 | 웹 게임 안 재배포 | AI·NFT | 담긴 것 | 주의점 |
|---|---|---|---|---|---|
| 1. [Ninja Adventure](https://pixel-boy.itch.io/ninja-adventure-asset-pack) (pixel-boy) | CC0 1.0 / 가능 / 가능 | 가능(CC0) | 조항 없음. 생성 AI 미사용 표기 | 타일, 캐릭터 50+, 몬스터 30+, 보스 9, 아이템, UI, 효과, 음악 37, 효과음 100+ | 닌자풍(일본색)이라 동양 동화 분위기에 가장 가깝지만 한국풍은 아님 |
| 2. [Serene Village revamped](https://limezu.itch.io/serenevillage2) (LimeZu) | CC BY 4.0 / 가능 / 가능 | 가능(표기 필수) | 조항 없음. 생성 AI 미사용 표기 | 지형, 나무, 바위, 집 24종, 움직이는 사물 | 마을 타일만 있음(몬스터 없음). 동양풍 아님. 페이지의 캐릭터 안내는 별도 팩(Modern Interiors) 이야기 |
| 3. [16x16 Characters & Monsters](https://larchrow.itch.io/larchrow-16x16-characters-monsters) (larchrow) | 자체 라이선스 / 가능 / 미확인 | 게임 안 사용 가능. 원본 그대로 또는 다른 에셋 팩의 일부로 재배포·판매 금지 | 조항 미확인. 생성 AI 미사용 표기 | 영웅·NPC 8, 몬스터 10(대기·이동·피격·사망) | 서양 판타지풍, 타일 없음. 수정 허용 여부가 페이지에 없으므로 고치기 전에 동봉 LICENSE 확인. 웹에서 PNG가 그대로 내려받아지는 것이 "재배포"인지 불명확 |

표기문(2·3번의 문구는 페이지가 지정한 형식이 없어 우리가 정한 것):

1. 의무 없음. 넣는다면: `Ninja Adventure Asset Pack by pixel-boy (CC0) - https://pixel-boy.itch.io/ninja-adventure-asset-pack`
2. 필수: `"Serene Village - revamped" by LimeZu, CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) - https://limezu.itch.io/serenevillage2` (고쳤으면 끝에 `, 수정함`)
3. 의무 없음. 넣는다면: `16x16 Characters & Monsters by larchrow - https://larchrow.itch.io/larchrow-16x16-characters-monsters`

## 음악·효과음 후보

| 후보 | 라이선스 | 담긴 것 | 주의점 | 표기문(선택) |
|---|---|---|---|---|
| [8 Bit Retro RPG Music](https://dancramp.itch.io/8-bit-retro-rpg-music-asset-pack) (dancramp) | CC0 1.0: 상업·수정·재배포 가능, 표기 선택 | 반복 음악 13곡(약 12분, WAV) | 동양풍 아님. 생성 AI 미사용 표기 | `Music by dancramp (CC0) - https://dancramp.itch.io/8-bit-retro-rpg-music-asset-pack` |
| [64 Retro RPG SFX](https://fungfungfung.itch.io/free-64-retro-rpg-sfx-cc0) (fungfungfung) | CC0 1.0: 상업·수정·재배포 가능, 표기 요구 없음 | 효과음 64개(전투, 획득, UI, 이동, 마법 등, WAV) | 생성 AI 미사용 표기 | `SFX by fungfungfung (CC0) - https://fungfungfung.itch.io/free-64-retro-rpg-sfx-cc0` |

## 권장

그림과 소리를 한 번에 해결하려면 1번(CC0)이 가장 안전하다. 2·3번은 화풍이 서로 달라 섞기 전에 색과 외곽선을 맞춰 봐야 한다.
