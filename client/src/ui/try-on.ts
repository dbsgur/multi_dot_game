import type { World } from '../game/world';
import { gearWith } from '../game/worn';
import { figureKey } from '../render/figure';
import { h } from './dom';
import { drawPerson } from './person-icon';

const LABEL = '끼면 보일 모습';

/** `item`을 끼면 보일 내 모습. 장비 설명의 이름 옆에 놓는다. 지금과 다를 것이 없으면 비어 있다. */
export function tryOn({ self }: World, item: number): HTMLElement[] {
  if (!self) return [];
  const worn = gearWith(self, item);
  if (figureKey(self.look, worn) === figureKey(self.look, self)) return [];
  const person = drawPerson(self.look, worn, 2, 'preview');
  return [h('span', { className: 'try-on', title: LABEL, attrs: { role: 'img', 'aria-label': LABEL } }, person)];
}
