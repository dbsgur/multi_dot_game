import { type Container, Sprite, type Text } from 'pixi.js';
import { kindOf } from '../game/data';
import { DELTA, type Pose } from '../game/motion';
import { type Character, FALL_MS } from '../game/world';
import { Dir } from '../net/protocol';
import { Fade, covers } from './cover';
import { BAR_HEIGHT, HealthBar } from './health-bar';
import { type NameTone, createBubble, createNameTag } from './labels';
import { reducesMotion } from './reduced-motion';
import {
  GHOST,
  SHADOW,
  attackName,
  isMirrored,
  monsterName,
  playerName,
} from './sheet';
import { StatusMarks } from './status-marks';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';

const MONSTER_IDLE_MS = 500;
const ATTACK_POSE_MS = 260;
const LUNGE_MS = 180;
const LUNGE_PX = 4;
const FLASH_MS = 90;
const FROZEN_TINT = 0x86b8e8;
/** 뒤에 선 나를 가리는 동안의 불투명도. */
const COVERING_ALPHA = 0.4;
const NAME_GAP = 2;
/** 마지막으로 때리거나 맞은 뒤 이만큼은 싸우는 중으로 본다. */
const FIGHT_MS = 3000;

const MONSTER_BAR = 0xd0594a;
const PLAYER_BAR = 0x92cfad;

export interface Layers {
  shadows: Container;
  sorted: Container;
  /** 캐릭터보다 앞에 그리는 이펙트. */
  air: Container;
  bars: Container;
  names: Container;
  bubbles: Container;
}

/** 화면에 보이는 캐릭터 하나의 그림, 그림자, 이름, 체력, 말풍선. */
export class Actor {
  /** 마지막으로 그린 프레임 번호. 이번 프레임에 그리지 않은 것은 화면에서 뺀다. */
  drawnIn = 0;
  private readonly body = new Sprite();
  private readonly shadow: Sprite;
  private readonly name: Text;
  private readonly bar: HealthBar;
  private readonly marks: StatusMarks;
  private bubble: { view: Container; until: number } | null = null;
  private shownFrame = '';
  private wasLit = false;
  private mirrored = false;
  private readonly covering = new Fade();
  /** 같은 줄에 선 것끼리의 앞뒤(0~1). 한 칸에 모여도 나는 맨 앞이고, 남들은 그림과 이름의 앞뒤가 같다. */
  private readonly order: number;

  constructor(
    readonly character: Character,
    private readonly textures: SheetTextures,
    private readonly layers: Layers,
    private readonly pixelRatio: number,
  ) {
    this.shadow = textures.sprite(SHADOW);
    // 여럿이 모여 싸울 때 글자가 그림을 가리지 않게, 몬스터 이름은 골랐을 때 위쪽 패널에만 적는다.
    const label = character.kind === 'monster' ? `Lv.${character.level}` : character.name;
    this.name = createNameTag(label, toneOf(character), pixelRatio);
    this.order = character.kind === 'self' ? 1 : character.id / 0x10000;
    this.name.zIndex = this.order;
    this.bar = new HealthBar(character.kind === 'monster' ? MONSTER_BAR : PLAYER_BAR);
    this.marks = new StatusMarks(textures, layers.air, layers.bars);
    layers.shadows.addChild(this.shadow);
    layers.sorted.addChild(this.body);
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
    this.marks.update(character, footX / camera.zoom, footY / camera.zoom, this.body.height, now);

    const headX = camera.originX + footX;
    let top = camera.originY + footY - this.body.height * camera.zoom;
    const showsBar = !character.dead && (targeted || character.hpPct < 100);
    this.bar.view.visible = showsBar;
    if (showsBar) {
      top -= (BAR_HEIGHT + NAME_GAP) * pixelRatio;
      this.bar.set(character.hpPct);
      this.bar.view.position.set(Math.round(headX) / pixelRatio, Math.round(top) / pixelRatio);
    }
    top -= (this.name.height + NAME_GAP) * pixelRatio;
    this.name.position.set(
      Math.round(headX - (this.name.width * pixelRatio) / 2) / pixelRatio,
      Math.round(top) / pixelRatio,
    );
    // 바로 위 칸의 몬스터와 그 체력을 가리지 않게, 싸우는 동안에는 내 이름을 감춘다.
    this.name.visible =
      character.kind !== 'self' ||
      now - Math.max(character.attackAt, character.hurtAt) >= FIGHT_MS;
    const scale = camera.zoom / pixelRatio;
    top -= this.marks.placeIcons(character, headX / pixelRatio, top / pixelRatio, scale, now) * pixelRatio;
    if (this.bubble && now >= this.bubble.until) this.clearBubble();
    this.bubble?.view.position.set(
      Math.round(headX) / pixelRatio,
      Math.round(top - NAME_GAP * pixelRatio) / pixelRatio,
    );
  }

  get showsName(): boolean {
    return this.name.visible;
  }

  hideName(): void {
    this.name.visible = false;
  }

  /** 뒤에 선 나를 가리는 동안에는 몸을 비치게 한다. */
  showBehind(pose: Pose, me: Pose, now: number): void {
    this.covering.toward(covers(pose, this.body, me), now);
    this.body.alpha = this.opacity;
  }

  /** 쓰러진 지 `age`만큼 지난 몬스터를 흐려지게 그린다. */
  updateFallen(pose: Pose, age: number, camera: Camera, now: number): void {
    this.update(pose, false, camera, now);
    this.hideName();
    this.shadow.alpha = 1 - age / FALL_MS;
    this.body.alpha = this.opacity * this.shadow.alpha;
  }

  /** 화면의 실제 픽셀 좌표가 이 그림 안이면 가운데에서 떨어진 거리, 아니면 null. */
  hitTest(x: number, y: number, camera: Camera): number | null {
    const width = this.body.width * camera.zoom;
    const height = this.body.height * camera.zoom;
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
  }

  private get opacity(): number {
    return 1 - this.covering.value * (1 - COVERING_ALPHA);
  }

  private draw(pose: Pose, now: number): void {
    const { character, body } = this;
    const attacking = now - character.attackAt < ATTACK_POSE_MS;
    const frozen = character.statuses.has('freeze', now);
    const dir = attacking ? character.attackDir : pose.dir;
    let frame: string;
    if (character.kind === 'monster') {
      // 몬스터는 옆모습뿐이라 위아래로 갈 때는 보던 쪽을 그대로 본다.
      if (dir === Dir.Left || dir === Dir.Right) this.mirrored = isMirrored(dir);
      frame = monsterName(character.key, frozen ? 0 : monsterStep(pose, character.id, now));
    } else if (character.dead) {
      this.mirrored = false;
      frame = GHOST;
    } else {
      this.mirrored = isMirrored(dir);
      frame = attacking
        ? attackName(kindOf(character.weapon), dir)
        : playerName(kindOf(character.weapon), dir, pose.frame);
    }
    const lit = now >= character.hurtAt && now - character.hurtAt < FLASH_MS && !reducesMotion();
    if (frame !== this.shownFrame || lit !== this.wasLit) {
      this.shownFrame = frame;
      this.wasLit = lit;
      this.textures.apply(body, frame, lit);
    }
    body.scale.x = this.mirrored ? -1 : 1;
    body.tint = frozen ? FROZEN_TINT : 0xffffff;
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

function toneOf(character: Character): NameTone {
  if (character.kind === 'player') return character.admin ? 'admin' : 'player';
  return character.kind;
}

function monsterStep(pose: Pose, id: number, now: number): number {
  if (pose.walking) return pose.frame === 0 ? 0 : 1;
  // 모두 한 박자로 움직이지 않게 저마다 어긋나게 한다.
  return Math.floor(now / MONSTER_IDLE_MS + id * 0.37) % 2;
}
