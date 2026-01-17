import { type Lesson, Guide } from '../game/guide';
import type { World } from '../game/world';
import { h, setText } from './dom';

const LESSONS: Readonly<Record<Lesson, readonly [title: string, text: string]>> = {
  walk: ['걷기', '방향키나 W A S D를 누르고 있으면 걷습니다.'],
  leave_town: [
    '사냥터로',
    '마을에서는 싸울 수 없습니다. 네 방향의 문 중 어디로 나가도 약한 몬스터가 있습니다.',
  ],
  attack: [
    '싸우기',
    '몬스터 가까이에서 Space를 누르고 있으면 공격합니다. 1은 스킬, Tab은 다음 대상입니다.',
  ],
};

/** 처음 몇 분 동안만 보이는 도움말. 해 보면 다음으로 넘어가고, 첫 몬스터를 잡으면 사라진다. */
export class GuidePanel {
  readonly element: HTMLElement;
  private readonly guide = new Guide();
  private readonly title = h('strong');
  private readonly text = h('p');

  constructor() {
    this.element = h(
      'section',
      { className: 'guide panel', hidden: true, attrs: { 'aria-label': '도움말', 'aria-live': 'polite' } },
      this.title,
      this.text,
    );
  }

  update(world: World): void {
    this.guide.update(world);
    const { lesson } = this.guide;
    this.element.hidden = lesson === null;
    if (!lesson) return;
    const [title, text] = LESSONS[lesson];
    setText(this.title, title);
    setText(this.text, text);
  }
}
