import { Container, Sprite, Texture } from 'pixi.js';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Aura } from '../game/aura';
import type { Person } from '../game/world';
import type { AuraStrips } from './aura-strips';
import { AuraView } from './aura-view';
import type { OutlineTextures } from './body-outline';
import { auraName } from './sheet';

vi.mock('./reduced-motion', () => ({ reducesMotion: () => false }));

const outlines = { of: () => ({ anchorX: 0.5, anchorY: 1, whole: new Texture(), rows: [] }) } as unknown as OutlineTextures;

/** 그림을 언제 받았는지 시험이 정한다. */
class FakeStrips {
  readonly ready = new Map<string, Texture[]>();

  arrive(name: string): Texture {
    const texture = new Texture({ defaultAnchor: { x: 0.5, y: 1 } });
    this.ready.set(name, [texture]);
    return texture;
  }

  frames(aura: Aura): Texture[] | null {
    return this.ready.get(auraName(aura) ?? '') ?? null;
  }
}

describe('사람에게 두르는 오라', () => {
  let person: { kind: string; id: number; rebirths: number; dead: boolean };
  let strips: FakeStrips;
  let ground: Container;
  let among: Container;
  let body: Sprite;
  let view: AuraView;

  beforeEach(() => {
    person = { kind: 'player', id: 3, rebirths: 0, dead: false };
    strips = new FakeStrips();
    ground = new Container();
    among = new Container({ sortableChildren: true });
    view = new AuraView(person as Person, outlines, strips as unknown as AuraStrips, ground, among);
    body = among.addChild(new Sprite());
  });

  /** 발의 높이가 `y`인 몸을 한 장면 그린다. */
  const draw = (y: number) => {
    body.zIndex = y;
    view.update({ name: 'player/orb/up/0', mirrored: false, sprite: body }, 0, y, 0);
    among.sortChildren();
  };
  /** 지금 타오르는 그림. 꺼져 있으면 null. */
  const burning = () => {
    const [flame] = ground.children as Sprite[];
    return flame?.visible ? flame.texture : null;
  };

  it('다음 그림을 받는 동안에는 앞선 오라가 꺼지지 않고, 받으면 바뀐다', () => {
    const small = strips.arrive('black_100');
    person.rebirths = 299;
    draw(0);
    const { zIndex } = ground.children[0]!;
    person.rebirths = 300;
    draw(0);
    expect(burning()).toBe(small);
    expect(ground.children[0]!.zIndex).toBe(zIndex);
    const large = strips.arrive('black_125');
    draw(0);
    expect(burning()).toBe(large);
    expect(ground.children[0]!.zIndex).toBeLessThan(zIndex);
  });

  it('처음 받는 동안에는 불꽃이 없고, 쓰러져 있는 동안에는 받은 것도 꺼진다', () => {
    person.rebirths = 40;
    draw(0);
    expect(burning()).toBeNull();
    const gray = strips.arrive('gray');
    draw(0);
    expect(burning()).toBe(gray);
    person.dead = true;
    draw(0);
    expect(burning()).toBeNull();
    person.dead = false;
    draw(0);
    expect(burning()).toBe(gray);
  });

  it('쓰러진 채 자리가 바뀌었다가 살아나도 테두리는 몸 뒤에 있다', () => {
    person.rebirths = 35;
    draw(100);
    person.dead = true;
    draw(90);
    person.dead = false;
    draw(90);
    expect(among.children.at(-1)).toBe(body);
  });
});
