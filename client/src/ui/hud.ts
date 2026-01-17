import type { Combat } from '../game/combat';
import { skillsOf } from '../game/data';
import type { WorldMap } from '../game/map';
import type { World } from '../game/world';
import type { Sheet } from '../render/sheet';
import { Banner } from './banner';
import { ChatBox } from './chat-box';
import { DeathPanel } from './death-panel';
import { h } from './dom';
import { GuidePanel } from './guide-panel';
import { Minimap } from './minimap';
import { Notice } from './notice';
import { SkillBar, type SkillBarActions } from './skill-bar';
import { StatusPanel } from './status-panel';
import { TargetPanel } from './target-panel';
import { ZoneWatch } from './zone-watch';

/** 체력이 이 비율 아래면 화면 가장자리로 알린다. */
const LOW_HP = 0.3;

interface HudOptions {
  root: HTMLElement;
  map: WorldMap;
  sheet: Sheet;
  job: number;
  /** 보내지 못했으면 false. */
  onSend(text: string): boolean;
  actions: SkillBarActions;
}

/** 게임 위에 얹는 DOM. */
export class Hud {
  readonly chat: ChatBox;
  readonly notice = new Notice();
  private readonly job: number;
  private readonly status = new StatusPanel();
  private readonly target = new TargetPanel();
  private readonly banner = new Banner();
  private readonly zones = new ZoneWatch(this.banner);
  private readonly guide = new GuidePanel();
  private readonly death = new DeathPanel();
  private readonly minimap: Minimap;
  private readonly skills: SkillBar;
  private readonly element: HTMLElement;

  constructor({ root, map, sheet, job, onSend, actions }: HudOptions) {
    this.job = job;
    this.chat = new ChatBox(onSend);
    this.minimap = new Minimap(map);
    this.skills = new SkillBar(sheet, job, actions);
    this.element = h(
      'div',
      { className: 'hud' },
      h('div', { className: 'low-hp-edge' }),
      h(
        'div',
        { className: 'side' },
        this.status.element,
        this.guide.element,
        h('p', { className: 'touch-hint' }, '키보드가 있어야 걸을 수 있습니다.'),
      ),
      this.minimap.element,
      this.target.element,
      this.banner.element,
      this.chat.element,
      this.notice.element,
      this.skills.element,
      this.death.element,
    );
    root.append(this.element);
  }

  update(world: World, combat: Combat, rtt: number | null, now: number): void {
    const { self, stats } = world;
    if (!self) return;
    this.status.update(world, rtt);
    this.target.update(combat.target);
    this.minimap.update(world);
    this.skills.update(world, combat, now);
    this.zones.update(world, now);
    this.guide.update(world);
    this.death.update(world.death, now);
    const low = stats !== null && !self.dead && stats.hp / stats.max_hp < LOW_HP;
    if (low && !this.element.classList.contains('low-hp')) {
      this.notice.show('체력이 낮습니다. 마을에서는 빨리 회복됩니다.', now);
    }
    this.element.classList.toggle('low-hp', low);
  }

  levelUp(level: number): void {
    const learned = skillsOf(this.job).find((skill) => skill.level === level);
    this.banner.show(
      'levelup',
      `레벨 ${level}`,
      learned
        ? `새 스킬 ${learned.name} (${learned.slot + 1}번)`
        : '체력과 마력이 모두 찼습니다.',
    );
  }

  setOnline(count: number): void {
    this.status.setOnline(count);
  }

  destroy(): void {
    this.element.remove();
  }
}
