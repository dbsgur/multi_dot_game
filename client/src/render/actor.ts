import { type Container, Sprite, type Text } from 'pixi.js';
import { DELTA, type Pose } from '../game/motion';
import { type Threat, foeTag } from '../game/foes';
import { tagText } from '../game/rebirth';
import { type Character, FALL_MS, type Person } from '../game/world';
import { Dir } from '../net/protocol';
import type { AuraStrips } from './aura-strips';
import { AuraView } from './aura-view';
import { Fade, covers } from './cover';
import { BODY, type Pose as FigurePose, attackPose, figureKey, walkPose } from './figure';
import type { FigureSet, FigureTextures } from './figure-textures';
import { BAR_HEIGHT, HealthBar } from './health-bar';
import { type NameTone, createBubble, createNameTag, paintNameTag } from './labels';
import { reducesMotion } from './reduced-motion';
import { GHOST, isMirrored, monsterName, shadowName } from './sheet';
import { StatusMarks } from './status-marks';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';
import { WeaponGlow } from './weapon-glow';

const MONSTER_IDLE_MS = 500;
const ATTACK_POSE_MS = 260;
const LUNGE_MS = 180;
const LUNGE_PX = 4;
const FLASH_MS = 90;
const FROZEN_TINT = 0x86b8e8;
/** 뒤에 선 나를 가리는 동안의 불투명도. */
const COVERING_ALPHA = 0.4;
/** 이보다 큰 몬스터만 비치게 한다. 작은 것은 뒤에 선 사람의 머리를 가리지 않는다. */
const TALL_PX = 28;
const NAME_GAP = 2;

const MONSTER_BAR = 0xd0594a;
const PLAYER_BAR = 0x92cfad;

export interface Layers {
  /** 바닥 바로 위. 다른 캐릭터와 보스의 경고를 가리지 않는다. */
  auras: Container;
  shadows: Container;
  sorted: Container;
  /** 캐릭터보다 앞에 그리는 이펙트. */
  air: Container;
  bars: Container;
  names: Container;
  bubbles: Container;
}

/** 사람을 그리는 데 쓰는 그림. */
export interface PersonArt {
  /** 모습과 장비마다의 몸, 환생한 사람의 테두리, 강화한 무기에 두를 빛. */
  figures: FigureTextures;
  /** 환생을 거듭한 사람의 발밑에 타오르는 오라. */
  strips: AuraStrips;
}

/** 화면에 보이는 캐릭터 하나의 그림, 그림자, 이름, 체력, 말풍선. */
export class Actor {
  /** 마지막으로 그린 프레임 번호. 이번 프레임에 그리지 않은 것은 화면에서 뺀다. */
  drawnIn = 0;
  private readonly body = new Sprite();
  private readonly shadow = new Sprite();
  private readonly name: Text;
  private readonly bar: HealthBar;
  private readonly marks: StatusMarks;
  private readonly aura: AuraView | null;
  private readonly glow: WeaponGlow | null;
  private bubble: { view: Container; until: number } | null = null;
  private shownFrame = '';
  /** 사람이면 지금 몸에 쓰는 그림과 자세. */
  private figure: FigureSet | null = null;
  /** 모습이나 장비가 바뀌었는데 아직 그리지 못한 새 그림. 그려질 때까지 앞서 쓰던 것을 그대로 쓴다. */
  private wanted: FigureSet | null = null;
  /** 마지막으로 본 모습과 장비, 그리고 그 그림의 열쇠. 바뀌었을 때만 열쇠를 다시 만든다. */
  private dressed = { look: -1, weapon: -1, armor: -1, accessory: -1, key: '' };
  private pose: FigurePose = 'down/0';
  private wasLit = false;
  private mirrored = false;
  private readonly covering = new Fade();
  /** 머리 위 아이콘의 위 끝(CSS 픽셀). 아이콘이 없으면 끝없이 아래다. */
  private iconsTop = Infinity;
  /** 같은 줄에 선 것끼리의 앞뒤(0~1). 한 칸에 모여도 나는 맨 앞이고, 남들은 그림과 이름의 앞뒤가 같다. */
  private readonly order: number;

  constructor(
    readonly character: Character,
    private readonly textures: SheetTextures,
    private readonly art: PersonArt,
    private readonly layers: Layers,
    private readonly pixelRatio: number,
  ) {
    this.name = createNameTag(tagOf(character), toneOf(character), pixelRatio);
    this.order = character.kind === 'self' ? 1 : character.id / 0x10000;
    this.name.zIndex = this.order;
    this.bar = new HealthBar(character.kind === 'monster' ? MONSTER_BAR : PLAYER_BAR);
    this.marks = new StatusMarks(textures, layers.air, layers.bars);
    layers.shadows.addChild(this.shadow);
    const armed = character.kind !== 'monster';
    // 같은 높이면 먼저 넣은 것이 뒤에 놓인다. 무기에서 번지는 빛, 몸의 테두리, 몸, 무기의 테두리 차례다.
    this.glow = armed ? new WeaponGlow(character) : null;
    if (this.glow) layers.sorted.addChild(this.glow.back);
    // 테두리는 몸보다 먼저 넣어야 몸 뒤에 놓인다.
    this.aura =
      character.kind === 'monster'
        ? null
        : new AuraView(character, art.strips, layers.auras, layers.sorted);
    layers.sorted.addChild(this.body);
    if (this.glow) layers.sorted.addChild(this.glow.front);
    layers.bars.addChild(this.bar.view);
    layers.names.addChild(this.name);
  }

  say(message: string, now: number): void {
    this.clearBubble();
    const view = createBubble(message, this.pixelRatio);
    this.layers.bubbles.addChild(view);
    this.bubble = { view, until: now + 3500 + message.length * 60 };
  }

  update(pose: Pose, targeted: boolean, camera: Camera, now: number): void {
    const { character, pixelRatio } = this;
    const footX = camera.footX(pose.x);
    const footY = camera.footY(pose.y);
    this.draw(pose, now);
    const lunge = this.lunge(now);
    const [lungeX, lungeY] = DELTA[character.attackDir]!;
    this.body.position.set(
      footX / camera.zoom + lungeX * lunge,
      footY / camera.zoom + lungeY * lunge,
    );
    this.body.zIndex = pose.y * TILE_PX + TILE_PX + 0.5 + this.order / 4;
    this.shadow.position.set(footX / camera.zoom, footY / camera.zoom - 2);
    const shown = character.kind === 'monster' || character.dead ? null : this.figure;
    const drawn = { figure: shown, pose: this.pose, mirrored: this.mirrored, sprite: this.body };
    this.aura?.update(drawn, footX / camera.zoom, footY / camera.zoom, now);
    this.glow?.update(drawn, now);
    this.marks.update(character, footX / camera.zoom, footY / camera.zoom, this.height, now);

    const headX = camera.originX + footX;
    let top = camera.originY + footY - this.height * camera.zoom;
    const showsBar = !character.dead && (targeted || character.hpPct < 100);
    this.bar.view.visible = showsBar;
    if (showsBar) {
      top -= (BAR_HEIGHT + NAME_GAP) * pixelRatio;
      this.bar.set(character.hpPct);
      this.bar.view.position.set(Math.round(headX) / pixelRatio, Math.round(top) / pixelRatio);
    }
    const tag = tagOf(character);
    if (this.name.text !== tag) this.name.text = tag;
    top -= (this.name.height + NAME_GAP) * pixelRatio;
    this.name.position.set(
      Math.round(headX - (this.name.width * pixelRatio) / 2) / pixelRatio,
      Math.round(top) / pixelRatio,
    );
    this.name.visible = true;
    const scale = camera.zoom / pixelRatio;
    const icons = this.marks.placeIcons(character, headX / pixelRatio, top / pixelRatio, scale, now);
    top -= icons * pixelRatio;
    this.iconsTop = icons > 0 ? top / pixelRatio : Infinity;
    if (this.bubble && now >= this.bubble.until) this.clearBubble();
    this.bubble?.view.position.set(
      Math.round(headX) / pixelRatio,
      Math.round(top - NAME_GAP * pixelRatio) / pixelRatio,
    );
  }

  /** 지금 몸에 쓰는 사람 그림의 열쇠. 사람이 아니거나 아직 그리지 못했으면 null. */
  get figureKey(): string | null {
    return this.figure?.key ?? null;
  }

  hideName(): void {
    this.name.visible = false;
  }

  /** 이름표의 색으로 얼마나 위험한 몬스터인지 알린다. */
  warn(threat: Threat): void {
    paintNameTag(this.name, threat === 'safe' ? 'monster' : threat);
  }

  /** 큰 몸이 뒤에 선 나를 가리는 동안에는 비치게 하고, 머리 위의 것은 내 것과 겹치지 않게 올린다. */
  showBehind(pose: Pose, me: Pose, mine: Actor, now: number): void {
    if (this.body.height <= TALL_PX) return;
    const covering = covers(pose, this.body, me);
    this.covering.toward(covering, now);
    this.body.alpha = this.opacity;
    if (covering) this.riseOver(mine);
  }

  /** 쓰러진 지 `age`만큼 지난 몬스터를 흐려지게 그린다. */
  updateFallen(pose: Pose, age: number, camera: Camera, now: number): void {
    this.update(pose, false, camera, now);
    // 아직 맞지 않은 것으로 보이는 동안에는 그대로 둔다.
    if (age > 0) this.hideName();
    this.shadow.alpha = 1 - age / FALL_MS;
    this.body.alpha = this.opacity * this.shadow.alpha;
  }

  /** 화면의 실제 픽셀 좌표가 이 그림 안이면 가운데에서 떨어진 거리, 아니면 null. */
  hitTest(x: number, y: number, camera: Camera): number | null {
    // 사람은 망토나 날개, 휘두르는 무기가 아니라 몸을 눌러야 골라진다.
    const person = this.character.kind !== 'monster';
    const width = (person ? BODY.w : this.body.width) * camera.zoom;
    const height = this.height * camera.zoom;
    const dx = Math.abs(camera.originX + this.body.x * camera.zoom - x);
    const dy = Math.abs(camera.originY + this.body.y * camera.zoom - height / 2 - y);
    const slack = 4 * camera.zoom;
    return dx <= width / 2 + slack && dy <= height / 2 + slack ? Math.hypot(dx, dy) : null;
  }

  destroy(): void {
    this.clearBubble();
    this.body.destroy();
    this.shadow.destroy();
    this.name.destroy();
    this.bar.view.destroy({ children: true });
    this.marks.destroy();
    this.aura?.destroy();
    this.glow?.destroy();
    this.swap(null);
    this.want(null);
  }

  /** 머리 위의 체력, 이름, 아이콘을 `other`의 것 위로 올린다. 이미 위에 있으면 그대로 둔다. */
  private riseOver(other: Actor): void {
    const { bar, name, pixelRatio } = this;
    const foot = bar.view.visible ? bar.view.y + BAR_HEIGHT : name.y + name.height;
    const rise = Math.ceil((foot + NAME_GAP - other.headTop) * pixelRatio) / pixelRatio;
    if (rise <= 0) return;
    bar.view.y -= rise;
    name.y -= rise;
    this.marks.riseIcons(rise);
  }

  /** 머리 위에 보이는 것 가운데 가장 위(CSS 픽셀). 아무것도 없으면 끝없이 아래다. */
  private get headTop(): number {
    const { bar, name } = this;
    return Math.min(
      this.iconsTop,
      name.visible ? name.y : Infinity,
      bar.view.visible ? bar.view.y : Infinity,
    );
  }

  private get opacity(): number {
    return 1 - this.covering.value * (1 - COVERING_ALPHA);
  }

  /** 머리 위의 것들을 올려놓을 몸의 높이. 사람은 무엇을 끼어 그림이 커져도 같다. */
  private get height(): number {
    return this.character.kind === 'monster' ? this.body.height : BODY.h;
  }

  private draw(pose: Pose, now: number): void {
    const { character, body } = this;
    const attacking = now - character.attackAt < ATTACK_POSE_MS;
    const frozen = character.statuses.has('freeze', now);
    const dir = attacking ? character.attackDir : pose.dir;
    const lit = now >= character.hurtAt && now - character.hurtAt < FLASH_MS && !reducesMotion();
    // 사람은 모습과 장비마다 그림이 달라 아틀라스에 없다. 살아 있는 동안에는 그 자리에서 그린 것을 쓴다.
    const figure = character.kind === 'monster' ? null : this.dress(character);
    let frame: string;
    if (character.kind === 'monster') {
      // 몬스터는 옆모습뿐이라 위아래로 갈 때는 보던 쪽을 그대로 본다.
      if (dir === Dir.Left || dir === Dir.Right) this.mirrored = isMirrored(dir);
      frame = monsterName(character.race.key, frozen ? 0 : monsterStep(pose, character.id, now));
    } else if (character.dead) {
      this.mirrored = false;
      frame = GHOST;
    } else {
      this.mirrored = isMirrored(dir);
      this.pose = attacking ? attackPose(dir) : walkPose(dir, pose.frame);
      frame = figure ? `${figure.key}:${this.pose}` : '';
    }
    // 처음 보는 모습을 아직 그리지 못했으면 한두 프레임 동안 이름과 그림자만 보인다.
    body.visible = frame !== '';
    if (frame !== '' && (frame !== this.shownFrame || lit !== this.wasLit)) {
      this.shownFrame = frame;
      this.wasLit = lit;
      if (figure && !character.dead) {
        const art = figure.body(this.pose);
        body.texture = lit ? art.lit : art.texture;
        body.anchor.set(art.anchorX, art.anchorY);
      } else this.textures.apply(body, frame, lit);
      this.textures.apply(this.shadow, shadowName(frame, figure ? BODY.w : body.texture.width));
    }
    body.scale.x = this.mirrored ? -1 : 1;
    body.tint = frozen ? FROZEN_TINT : 0xffffff;
  }

  /** 지금 모습과 장비에 맞는 그림. 새 그림을 아직 그리지 못했으면 앞서 쓰던 것이고, 그것도 없으면 null이다. */
  private dress(person: Person): FigureSet | null {
    const { look, weapon, armor, accessory } = person;
    const last = this.dressed;
    if (last.look !== look || last.weapon !== weapon || last.armor !== armor || last.accessory !== accessory) {
      this.dressed = { look, weapon, armor, accessory, key: figureKey(look, person) };
    }
    const { key } = this.dressed;
    if (this.figure?.key === key) this.want(null);
    else if (this.wanted?.key !== key) this.want(this.art.figures.hold(look, this.dressed, person.kind === 'self'));
    if (this.wanted?.ready) {
      this.swap(this.wanted);
      this.wanted = null;
    }
    return this.figure;
  }

  /** 다 쓴 그림은 돌려준다. */
  private swap(next: FigureSet | null): void {
    if (this.figure) this.art.figures.release(this.figure);
    this.figure = next;
  }

  private want(next: FigureSet | null): void {
    if (this.wanted) this.art.figures.release(this.wanted);
    this.wanted = next;
  }

  /** 때리는 쪽으로 몸을 내밀었다 돌아오는 거리. */
  private lunge(now: number): number {
    const t = (now - this.character.attackAt) / LUNGE_MS;
    if (t < 0 || t >= 1 || reducesMotion()) return 0;
    return Math.round(Math.sin(t * Math.PI) * LUNGE_PX);
  }

  private clearBubble(): void {
    this.bubble?.view.destroy({ children: true });
    this.bubble = null;
  }
}

/** 여럿이 모여 싸울 때 글자가 그림을 가리지 않게, 몬스터 이름은 골랐을 때 위쪽 패널에만 적는다. */
function tagOf(character: Character): string {
  return character.kind === 'monster' ? foeTag(character.race) : tagText(character);
}

function toneOf(character: Character): NameTone {
  if (character.kind === 'player') return character.admin ? 'admin' : 'player';
  return character.kind;
}

function monsterStep(pose: Pose, id: number, now: number): number {
  if (pose.walking) return pose.frame === 0 ? 0 : 1;
  // 모두 한 박자로 움직이지 않게 저마다 어긋나게 한다.
  return Math.floor(now / MONSTER_IDLE_MS + id * 0.37) % 2;
}
