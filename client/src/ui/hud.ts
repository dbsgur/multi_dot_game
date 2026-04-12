import type { Combat } from '../game/combat';
import { BOSS, SKILL_KEYS, isUltimate, isUnlocked, kindOf, skillsOf } from '../game/data';
import { directionTo } from '../game/direction';
import { type Focus, earnedLines, focusOf } from '../game/focus';
import type { WorldMap } from '../game/map';
import { type Boons, boonText, pickedBetween } from '../game/rebirth';
import { distance } from '../game/targeting';
import type { World } from '../game/world';
import { homeOf } from '../game/zones';
import type { Sheet } from '../render/sheet';
import { Banner } from './banner';
import { BOSS_FELL, BossClock, BossPanel } from './boss-panel';
import { type ChatActions, ChatBox } from './chat-box';
import { DeathPanel } from './death-panel';
import { h } from './dom';
import { GuidePanel } from './guide-panel';
import { LowHpLine } from './low-hp';
import type { Menu } from './menu';
import { Minimap } from './minimap';
import { Notice } from './notice';
import { SkillBar, type SkillBarActions } from './skill-bar';
import { StatusPanel } from './status-panel';
import { TargetPanel } from './target-panel';
import { WeaponRack } from './weapon-rack';
import { ZoneWatch } from './zone-watch';

/** 전념 안내는 읽고 정할 시간이 있어야 한다. */
const ADVICE_MS = 8000;

interface HudOptions {
  root: HTMLElement;
  map: WorldMap;
  /** 맵 전체를 칠한 그림. */
  picture: HTMLCanvasElement;
  sheet: Sheet;
  chat: ChatActions;
  /** 지도 아래의 단추와, 게임 위에 뜨는 창들. */
  menu: Pick<Menu, 'bar' | 'layers' | 'toggleMap'>;
  actions: SkillBarActions;
}

/** 게임 위에 얹는 DOM. */
export class Hud {
  readonly chat: ChatBox;
  readonly notice = new Notice();
  private readonly advice = new Notice('advice panel', ADVICE_MS);
  private readonly lowHp = new LowHpLine();
  private readonly status: StatusPanel;
  private readonly target: TargetPanel;
  private readonly boss: BossPanel;
  private readonly bossClock = new BossClock();
  private readonly banner = new Banner();
  private readonly zones = new ZoneWatch(this.banner);
  private readonly guide = new GuidePanel();
  private readonly death = new DeathPanel();
  private readonly minimap: Minimap;
  private readonly skills: SkillBar;
  private readonly rack: WeaponRack;
  private readonly element: HTMLElement;

  constructor({ root, map, picture, sheet, chat, menu, actions }: HudOptions) {
    this.chat = new ChatBox(chat);
    this.status = new StatusPanel(sheet);
    this.target = new TargetPanel(sheet);
    this.boss = new BossPanel(sheet);
    this.minimap = new Minimap(map, picture, () => menu.toggleMap());
    this.minimap.element.append(this.bossClock.element);
    this.skills = new SkillBar(sheet, actions);
    this.rack = new WeaponRack(sheet, actions.takeArm);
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
      h('div', { className: 'corner' }, this.minimap.element, menu.bar.element),
      h('div', { className: 'foes' }, this.boss.element, this.target.element),
      this.banner.element,
      this.chat.element,
      h(
        'div',
        { className: 'deck' },
        h(
          'div',
          { className: 'deck-notes' },
          this.advice.element,
          this.lowHp.element,
          this.notice.element,
        ),
        this.rack.element,
        this.skills.element,
      ),
      this.death.element,
      ...menu.layers,
    );
    root.append(this.element);
  }

  /** 가리키고 있는 칸의 사거리. 없으면 0. */
  get reach(): number {
    return this.skills.reach;
  }

  update(world: World, combat: Combat, rtt: number | null, now: number): void {
    const { self, stats, me } = world;
    if (!self) return;
    this.status.update(world, rtt, now);
    this.target.update(world, combat, now);
    this.boss.update(world, now);
    this.bossClock.update(world, now);
    this.minimap.update(world);
    this.skills.update(world, combat, now);
    this.rack.update(world);
    this.zones.update(world, now);
    this.banner.update(now);
    this.guide.update(world);
    this.death.update(world.death, homeOf(me.x, me.y).name, now);
    this.element.classList.toggle('low-hp', this.lowHp.update(self.dead ? null : stats));
  }

  /** `before`는 레벨이 오르기 전의 레벨과 전념. 그사이 열린 스킬을 알린다. */
  levelUp({ self, stats, focus }: World, before: { level: number; focus: Focus }): void {
    if (!self || !stats) return;
    const kind = kindOf(self.weapon);
    const learned = skillsOf(kind).flatMap((skill, i) => {
      // 필살기는 전념의 줄에서 알린다.
      if (isUltimate(skill)) return [];
      const was = isUnlocked(skill, before.level, focusOf(before.focus, kind));
      const is = isUnlocked(skill, stats.level, focusOf(focus, kind));
      return is && !was ? [`${skill.name} (${SKILL_KEYS[i]}번)`] : [];
    });
    const earned = earnedLines(before.focus, focus);
    this.banner.show(
      learned.length + earned.length > 0 ? 'learned' : 'levelup',
      `레벨 ${stats.level}`,
      learned.length > 0 ? `새 스킬 ${learned.join(', ')}` : '체력과 마력이 모두 찼습니다.',
      ...earned,
    );
  }

  /** `before`는 환생하기 전의 은혜. */
  reborn({ self, boons }: World, before: Boons): void {
    // 셀 수 있는 끝까지 고른 뒤에는 늘어난 것이 없다.
    const picked = pickedBetween(before, boons);
    this.banner.show(
      'reborn',
      `환생 ${self!.rebirths}번째`,
      ...(picked ? [boonText(boons, picked.boon, picked.kind)] : []),
      '가방의 장비는 레벨이 되면 다시 낄 수 있습니다.',
    );
  }

  /** 싸우기 전에 알아야 할 전념 안내. null이면 지운다. */
  advise(text: string | null, now: number): void {
    if (text === null) this.advice.clear();
    else this.advice.show(text, now);
  }

  /** 바로 이동해 왔다. 방금 본 이름이라도 어디인지 다시 알린다. */
  arrived(): void {
    this.zones.forget();
  }

  bossAppeared({ me }: World): void {
    this.banner.show(
      'danger',
      `${BOSS.name} 등장`,
      `제단은 ${directionTo(me, BOSS)}으로 ${distance(me, BOSS)}칸`,
      '20레벨 이상 추천',
    );
  }

  /** `prize`는 내가 받은 보상. */
  bossFell(prize: string): void {
    this.banner.show('victory', BOSS_FELL, prize);
  }

  rareFound(name: string): void {
    this.banner.show('rare', `희귀! ${name}`);
  }

  /** 운영자의 공지. 지나간 뒤에도 언제 것인지 알 수 있게 대화창에 시각과 함께 남긴다. */
  announce(text: string): void {
    this.banner.show('notice', '공지', text);
    const at = new Date().toLocaleTimeString('ko-KR', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
    this.chat.add('notice', `[공지 ${at}] ${text}`);
  }

  setOnline(count: number): void {
    this.status.setOnline(count);
  }

  destroy(): void {
    this.element.remove();
  }
}
