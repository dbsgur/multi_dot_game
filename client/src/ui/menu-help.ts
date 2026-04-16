import { FOCUS, HELP_REACH, MAX_LEVEL, REBIRTH, WEAPONS, aimsAhead } from '../game/data';
import { DEADLY_BLOWS, RISKY_BLOWS } from '../game/foes';
import { HOME_TOWN } from '../game/zones';
import { h } from './dom';
import { GameWindow } from './menu-window';

/** 게임에서 쓰는 모든 키. 새 키를 더하면 여기에도 적는다. */
const KEYS: readonly (readonly [title: string, rows: readonly (readonly [keys: string[], text: string])[]])[] = [
  [
    '걷기와 싸우기',
    [
      [['W', 'A', 'S', 'D'], '걷기. 방향키로도 됩니다'],
      [['Space'], '누르고 있으면 공격'],
      [['1', '~', '9', 'Z'], '스킬. Z는 이동 스킬'],
      [['Q'], '다음 무기로 바꾸기'],
      [['Shift', '1', '~', '9'], '무기걸이의 무기 들기(환생해서 무기 칸을 늘렸을 때)'],
      [['E', 'R'], '체력 물약, 마력 물약'],
      [['Tab'], '다음 몬스터 고르기. 눌러서 골라도 됩니다'],
      [['Esc'], '열린 창 닫기, 고른 대상 풀기'],
    ],
  ],
  [
    '그 밖에',
    [
      [['Enter'], '대화하기. 말한 사람의 이름을 누르면 차단하거나 신고합니다'],
      [['I'], '가방. B도 됩니다'],
      [['F'], '상점 주인, 대장장이와 이야기하기. 지도의 초록 점에 있습니다'],
      [['M'], '지도. 안전 구역에서 가 본 다른 안전 구역을 누르면 바로 이동합니다'],
      [['P'], '내 계정. 가입, 비밀번호, 차단'],
      [['O'], `환생. ${MAX_LEVEL}레벨이 되면 할 수 있습니다`],
      [['L'], '겉모습 바꾸기. 값은 없습니다'],
      [['H'], '도움말'],
      [['Shift', 'Tab'], '화면의 단추로 가기'],
    ],
  ],
];

const SELF_AIMING = WEAPONS.filter((weapon) => !aimsAhead(weapon)).map(({ name }) => name);
const AIM_HELP =
  `${SELF_AIMING.join(', ')}의 스킬은 닿는 몬스터를 저절로 골라 씁니다. ` +
  '다른 무기의 스킬은 바라보는 쪽으로만 나가, 그쪽에 있는 몬스터만 맞습니다. ' +
  '기본 공격은 어느 무기든 저절로 돌아서서 때리므로, 한 대 치면 그쪽으로 스킬을 쓸 수 있습니다. ' +
  '맞힐 몬스터가 없어도 스킬은 바라보는 쪽의 허공에 나가고, 마력과 재사용 대기는 그대로 씁니다. ' +
  '화면 전체를 때리는 필살기만은 보이는 몬스터가 있어야 나갑니다.';

const MOVE_HELP =
  '무기마다 이동 스킬이 하나 있고 Z로 씁니다. 바라보는 쪽으로 몇 칸을 한 번에 가고 벽 앞에서 멈춥니다. ' +
  '활만 보던 쪽을 본 채 뒤로 물러납니다. 안전 구역에서도 쓸 수 있습니다.';

const { first_level, levels_per_band, bands, power_per_band } = FOCUS;
const BANDS = Array.from({ length: bands }, (_, i) => {
  const from = i * levels_per_band;
  return `${Math.max(from, first_level)}~${from + levels_per_band}`;
}).join(', ');

const FOCUS_HELP: readonly string[] = [
  `${BANDS}레벨을 한 종류 무기로만 싸우면 그 무기의 스킬이 하나 더 열리고 모두 ${Math.round(power_per_band * 100)}% 강해집니다.`,
  `${first_level}레벨 전에는 어떤 무기로 싸워도 됩니다.`,
  '무기마다 전념을 여섯 번까지 이어 쌓습니다. 셋까지는 스킬이 하나씩 열리고, 여섯을 채우면 필살기(9번)가 열립니다.',
  '환생해서 무기 칸을 늘리면 한 칸마다 한 종류를 더 함께 전념할 수 있습니다.',
];

const REBIRTH_HELP =
  `${MAX_LEVEL}레벨이 되면 어디서든 환생할 수 있습니다. 1레벨로 돌아가는 대신, 무기 칸·스킬 재사용·공격력·이동 속도 가운데 하나를 영영 얻습니다. ` +
  '전념과 장비와 골드는 남고, 끼던 장비도 그대로 낍니다. 못 채운 전념은 다음 삶에서 이어 채울 수 있습니다. ' +
  `어디서 하든 ${HOME_TOWN.name}에서 다시 시작합니다.`;

const OUTER_HELP: readonly string[] = [
  `환생할 때마다 최대 체력과 방어력이 ${REBIRTH.body_percent}%씩, 최대 마력이 ${REBIRTH.mp_percent}%씩(두 배까지) 오릅니다. ${HOME_TOWN.name}과 사냥터 바깥은 그렇게 강해진 사람의 땅입니다.`,
  "바깥 몬스터의 머리 위에 적힌 '환생 5+'는 다섯 번은 환생하고 오기를 권한다는 뜻입니다. " +
    `이름이 빨간 몬스터는 ${DEADLY_BLOWS}대 안에, 노란 몬스터는 ${RISKY_BLOWS}대 안에 나를 쓰러뜨립니다.`,
  '경험치와 골드는 내가 환생한 만큼, 그 몬스터가 줄 수 있는 데까지 더 받습니다. 환생한 적이 없으면 고급 사냥터와 다르지 않습니다.',
  `바깥 땅에서 친구를 도와 보상을 받으려면 안전 구역 밖에서, 도운 상대의 ${HELP_REACH}칸 안에 함께 있어야 합니다.`,
  '땅마다 그곳에서만 나오는 장비가 있습니다. 레벨이 16은 되어야 나옵니다.',
];

export class HelpWindow extends GameWindow {
  constructor(onClose: () => void) {
    super('help', '도움말', onClose);
    this.body.append(
      ...KEYS.flatMap(([title, rows]) => [
        h('h3', {}, title),
        h(
          'dl',
          { className: 'keys' },
          ...rows.flatMap(([keys, text]) => [
            h('dt', {}, ...keys.map((key) => (key === '~' ? '~' : h('kbd', {}, key)))),
            h('dd', {}, text),
          ]),
        ),
      ]),
      h('h3', {}, '스킬의 대상'),
      h('p', {}, AIM_HELP),
      h('h3', {}, '이동 스킬'),
      h('p', {}, MOVE_HELP),
      h('h3', {}, '전념'),
      ...FOCUS_HELP.map((text) => h('p', {}, text)),
      h('h3', {}, '환생'),
      h('p', {}, REBIRTH_HELP),
      h('h3', {}, '바깥 땅'),
      ...OUTER_HELP.map((text) => h('p', {}, text)),
    );
  }

  /** 늘 같은 내용이다. */
  refresh(): void {}
}
