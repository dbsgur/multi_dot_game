import { type Container, Sprite } from 'pixi.js';
import { frameAt } from '../game/fx';
import type { Character } from '../game/world';
import { StatusKind } from '../net/protocol';
import { fxName, statusIcon } from './sheet';
import type { SheetTextures } from './textures';

/** 방패와 보호막을 캐릭터 가운데에 겹치는 높이. */
const COVER_LIFT_PX = 11;
const COVER_FRAME_MS = 300;
/** 오래 걸려 있는 동안 캐릭터를 가리지 않게 한다. */
const COVER_ALPHA = 0.75;
/** 별은 머리에 조금 걸치게 돈다. */
const STARS_DROP_PX = 3;
const ICON_PX = 10;
/** 머리 위에 띄워 싸움에 바로 쓰는 것. 나머지는 대상 칸에서 본다. */
const OVERHEAD = [StatusKind.freeze, StatusKind.root, StatusKind.taunt] as const;

/** 걸린 효과를 몸에 겹치거나 머리 위에 띄운다. 걸린 것이 없으면 아무것도 만들지 않는다. */
export class StatusMarks {
  private cover: Sprite | null = null;
  private stars: Sprite | null = null;
  private icons: Sprite[] = [];

  /** `body`는 몸에 겹치는 것, `overhead`는 확대하지 않는 머리 위 층. */
  constructor(
    private readonly textures: SheetTextures,
    private readonly body: Container,
    private readonly overhead: Container,
  ) {}

  /** `x`, `y`는 발의 그림 픽셀 좌표, `height`는 몸의 높이. */
  update(character: Character, x: number, y: number, height: number, now: number): void {
    const { statuses, dead } = character;
    const cover = dead
      ? null
      : statuses.has('shield', now)
        ? 'shield'
        : statuses.has('reduce', now) || statuses.has('reflect', now)
          ? 'guard'
          : null;
    this.cover = this.show(this.cover, cover && fxName(cover, 1 + (Math.floor(now / COVER_FRAME_MS) % 2)));
    this.cover?.position.set(x, y - COVER_LIFT_PX);
    if (this.cover) this.cover.alpha = COVER_ALPHA;
    const stunned = !dead && statuses.has('stun', now);
    this.stars = this.show(this.stars, stunned ? fxName('stun', frameAt('stun', now, Infinity)) : null);
    this.stars?.position.set(x, y - height + STARS_DROP_PX);
  }

  /** 머리 위 아이콘을 놓고 차지한 높이를 돌려준다. `x`, `bottom`은 놓을 자리, `scale`은 그림 1픽셀의 크기. */
  placeIcons(character: Character, x: number, bottom: number, scale: number, now: number): number {
    const active =
      character.kind === 'monster' && !character.dead
        ? character.statuses.active(now).filter(({ kind }) => (OVERHEAD as readonly number[]).includes(kind))
        : [];
    while (this.icons.length > active.length) this.icons.pop()!.destroy();
    while (this.icons.length < active.length) {
      const icon = new Sprite();
      this.icons.push(icon);
      this.overhead.addChild(icon);
    }
    if (active.length === 0) return 0;
    const size = ICON_PX * scale;
    const left = x - (size * active.length) / 2;
    active.forEach(({ kind }, i) => {
      const icon = this.icons[i]!;
      this.textures.apply(icon, statusIcon(kind)!);
      icon.scale.set(scale);
      icon.position.set(Math.round(left + i * size), Math.round(bottom - size));
    });
    return size;
  }

  /** 머리 위의 아이콘을 `px`만큼 올린다. */
  riseIcons(px: number): void {
    for (const icon of this.icons) icon.y -= px;
  }

  destroy(): void {
    this.cover?.destroy();
    this.stars?.destroy();
    for (const icon of this.icons) icon.destroy();
  }

  private show(sprite: Sprite | null, name: string | null): Sprite | null {
    if (name === null) {
      sprite?.destroy();
      return null;
    }
    const shown = sprite ?? this.body.addChild(new Sprite());
    this.textures.apply(shown, name);
    return shown;
  }
}
