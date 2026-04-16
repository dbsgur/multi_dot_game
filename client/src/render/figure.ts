import { RGBA } from '../../art/palette.mjs';
import { type Canvas, type Facing, edgeOf, figureOf } from '../../art/sprites/heroes/index.mjs';
import { unpackLook } from '../game/look';
import { type Worn, shownGear } from '../game/worn';
import { Dir } from '../net/protocol';

/** 몸의 크기. 망토나 날개가 달리면 그림은 이보다 커지지만 이름표나 체력 막대는 이 높이에 맞춘다. */
export const BODY = { w: 16, h: 24 } as const;

/** 사람 그림 한 장. 색은 RGBA가 차례로 들어 있다. 크기는 장비에 따라 다르다. */
export interface Picture {
  readonly w: number;
  readonly h: number;
  /** 0~1. 발이 놓이는 곳. 몸은 여기서 위로 `BODY`만큼이다. */
  readonly anchorX: number;
  readonly anchorY: number;
  readonly data: Uint8ClampedArray<ArrayBuffer>;
  /** 같은 크기로, 무기가 보이는 자리만 칠한 것. 둘레의 선은 밝고 안쪽은 어둡다. */
  readonly edge: Uint8ClampedArray<ArrayBuffer>;
}

export type Pose = `${Facing}/${0 | 1 | 2}` | `attack/${Facing}`;

const FACINGS: readonly Facing[] = ['down', 'up', 'side'];
/** 한 사람이 취하는 모든 자세. 서 있기와 걷기 둘, 공격이 방향마다 있다. */
export const POSES: readonly Pose[] = FACINGS.flatMap((facing): Pose[] => [
  `${facing}/0`, `${facing}/1`, `${facing}/2`, `attack/${facing}`,
]);

const FACING: Readonly<Record<number, Facing>> = {
  [Dir.Down]: 'down',
  [Dir.Up]: 'up',
  [Dir.Left]: 'side',
  [Dir.Right]: 'side',
};

/** `dir`을 보고 걷는 `frame`번째 그림. 옆모습은 왼쪽만 있어 오른쪽은 뒤집어 쓴다. */
export function walkPose(dir: number, frame: number): Pose {
  return `${FACING[dir] ?? 'down'}/${frame === 1 ? 1 : frame === 2 ? 2 : 0}`;
}

export function attackPose(dir: number): Pose {
  return `attack/${FACING[dir] ?? 'down'}`;
}

/** 같은 모습이 같은 장비를 하면 같은 그림이다. `모습/무기/갑옷/장신구`이고 장비는 item id다. */
export function figureKey(look: number, worn: Worn): string {
  const { weapon, armor, accessory } = shownGear(worn);
  return `${look}/${weapon}/${armor}/${accessory}`;
}

/** 다쳤을 때 번쩍이는 색. */
const LIT = [0xfb, 0xf5, 0xe3] as const;
/** 방금 그린 것 몇 개만 기억한다. 몸, 테두리, 무기 자리를 잇달아 떠낼 때 다시 그리지 않으려는 것이다. */
const REMEMBERED = 32;
const drawn = new Map<string, Pictures>();

/**
 * 한 차림의 그림 열두 장. 찾는 자세만 그때 색으로 푼다. 처음 화면은 앞모습 한 장만 쓴다.
 * 받은 그림을 쥐고 있어서, 무기의 자리(`edgeOf`)를 나중에 찾아도 같은 그림의 것이다.
 */
export class Pictures {
  private readonly made = new Map<Pose, Picture>();

  constructor(private readonly figure: ReturnType<typeof figureOf>) {}

  get(pose: Pose): Picture {
    let picture = this.made.get(pose);
    if (!picture) {
      const [group, at] = pose.split('/') as [Facing | 'attack', string];
      picture = pictureOf(group === 'attack' ? this.figure.attack[at as Facing] : this.figure[group][Number(at)]!);
      this.made.set(pose, picture);
    }
    return picture;
  }
}

/** `look`의 모습을 한 사람이 `worn`을 끼고 든 그림 열두 장. */
export function drawFigure(look: number, worn: Worn): Pictures {
  const key = figureKey(look, worn);
  let pictures = drawn.get(key);
  // 다시 넣어 가장 최근 것으로 만든다.
  if (pictures) drawn.delete(key);
  else pictures = new Pictures(figureOf(unpackLook(look), shownGear(worn)));
  drawn.set(key, pictures);
  if (drawn.size > REMEMBERED) drawn.delete(drawn.keys().next().value!);
  return pictures;
}

function pictureOf({ canvas, anchor }: { canvas: Canvas; anchor: { x: number; y: number } }): Picture {
  const edge: Canvas | undefined = edgeOf(canvas);
  return {
    w: canvas.width,
    h: canvas.height,
    anchorX: anchor.x,
    anchorY: anchor.y,
    data: toRgba(canvas),
    edge: edge ? toRgba(edge) : new Uint8ClampedArray(canvas.width * canvas.height * 4),
  };
}

/** 팔레트 번호로 칠한 그림을 RGBA로 푼다. */
export function toRgba({ pixels }: Canvas): Uint8ClampedArray<ArrayBuffer> {
  const data = new Uint8ClampedArray(pixels.length * 4);
  pixels.forEach((index, at) => {
    if (index !== 0) data.set(RGBA[index] ?? RGBA[0]!, at * 4);
  });
  return data;
}

/** 모양은 그대로 두고 한 색으로 칠한 것. 색조로는 어둡게만 만들 수 있어 따로 둔다. */
export function whiten(data: Uint8ClampedArray): Uint8ClampedArray<ArrayBuffer> {
  const lit = new Uint8ClampedArray(data.length);
  for (let at = 0; at < data.length; at += 4) {
    const alpha = data[at + 3]!;
    if (alpha !== 0) lit.set([...LIT, alpha], at);
  }
  return lit;
}
