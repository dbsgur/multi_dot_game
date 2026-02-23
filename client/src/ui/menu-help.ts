import { h } from './dom';
import { GameWindow } from './menu-window';

/** 게임에서 쓰는 모든 키. 새 키를 더하면 여기에도 적는다. */
const KEYS: readonly (readonly [title: string, rows: readonly (readonly [keys: string[], text: string])[]])[] = [
  [
    '걷기와 싸우기',
    [
      [['W', 'A', 'S', 'D'], '걷기. 방향키로도 됩니다'],
      [['Space'], '누르고 있으면 공격'],
      [['1', '~', '8'], '스킬'],
      [['Q'], '손에 든 무기와 예비 무기 바꾸기'],
      [['E'], '체력 물약'],
      [['R'], '마력 물약'],
      [['Tab'], '다음 몬스터 고르기. 눌러서 골라도 됩니다'],
      [['Esc'], '열린 창 닫기, 고른 대상 풀기'],
    ],
  ],
  [
    '그 밖에',
    [
      [['Enter'], '대화하기. 말한 사람의 이름을 누르면 차단하거나 신고합니다'],
      [['I'], '가방. B도 됩니다'],
      [['F'], '마을에서 상점 주인, 대장장이와 이야기하기. 지도의 초록 점에 있습니다'],
      [['P'], '내 계정. 가입, 비밀번호, 차단한 사람'],
      [['H'], '도움말'],
      [['Shift', 'Tab'], '화면의 단추로 가기'],
    ],
  ],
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
    );
  }

  /** 늘 같은 내용이다. */
  refresh(): void {}
}
