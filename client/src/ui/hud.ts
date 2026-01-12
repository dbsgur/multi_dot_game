import jobData from '@shared/data/jobs.json' with { type: 'json' };
import type { WorldMap } from '../game/map';
import type { World } from '../game/world';
import { ChatBox } from './chat-box';
import { h, setText } from './dom';
import { Minimap } from './minimap';

/** 게임 위에 얹는 DOM. 전투 화면은 여기에 패널을 더하면 된다. */
export class Hud {
  readonly chat: ChatBox;
  private readonly minimap: Minimap;
  private readonly name = h('strong');
  private readonly job = h('span');
  private readonly online = h('span');
  private readonly ping = h('span');
  private readonly element: HTMLElement;

  constructor(root: HTMLElement, map: WorldMap, onSend: (text: string) => boolean) {
    this.chat = new ChatBox(onSend);
    this.minimap = new Minimap(map);
    this.element = h(
      'div',
      { className: 'hud' },
      h(
        'section',
        { className: 'me panel', attrs: { 'aria-label': '내 정보' } },
        h('p', {}, this.name, this.job),
        h('p', { className: 'network' }, this.online, this.ping),
      ),
      this.minimap.element,
      this.chat.element,
      h('p', { className: 'hint' }, '이동 방향키 · WASD'),
      h('p', { className: 'touch-hint' }, '키보드가 있어야 걸을 수 있습니다.'),
    );
    root.append(this.element);
  }

  update(world: World, rtt: number | null): void {
    if (!world.self) return;
    setText(this.name, world.self.name);
    setText(this.job, jobData.jobs.find(({ id }) => id === world.self!.job)?.name ?? '');
    setText(this.ping, rtt === null ? '응답 대기' : `응답 ${rtt}ms`);
    this.minimap.update(world);
  }

  setOnline(count: number): void {
    setText(this.online, `접속 ${count.toLocaleString('ko-KR')}명`);
  }

  destroy(): void {
    this.element.remove();
  }
}
