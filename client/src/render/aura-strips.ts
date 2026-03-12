import { ImageSource, Rectangle, Texture } from 'pixi.js';
import type { Aura } from '../game/aura';
import { type AuraStrip, type Sheet, auraName } from './sheet';

/** 받지 못한 그림을 다시 받아 보기까지의 시간. */
const RETRY_MS = 10_000;

/**
 * 오라의 장면들. 환생을 거듭한 사람을 만날 때만 필요하므로 처음에 받지 않고 색마다 따로 받는다.
 * 그림을 푸는 일은 브라우저가 뒤에서 하므로 화면이 멈추지 않는다. 받는 동안에는 테두리만 보이거나 앞선 오라가 남는다.
 */
export class AuraStrips {
  private readonly ready = new Map<string, readonly Texture[]>();
  private readonly asked = new Set<string>();

  constructor(private readonly sheet: Sheet) {}

  /** 아직 받지 못했으면 받기 시작하고 null. */
  frames(aura: Aura): readonly Texture[] | null {
    const name = auraName(aura);
    const strip = name === null ? undefined : this.sheet.auras[name];
    if (name === null || !strip) return null;
    if (!this.asked.has(name)) {
      this.asked.add(name);
      load(name, strip).then(
        (frames) => this.ready.set(name, frames),
        () => setTimeout(() => this.asked.delete(name), RETRY_MS),
      );
    }
    return this.ready.get(name) ?? null;
  }
}

async function load(name: string, { w, h, columns, frames, footX, footY }: AuraStrip): Promise<Texture[]> {
  const response = await fetch(`${import.meta.env.BASE_URL}art/aura/${name}.png`);
  if (!response.ok) throw new Error(`${name}: ${response.status}`);
  const image = await createImageBitmap(await response.blob(), { premultiplyAlpha: 'premultiply' });
  const source = new ImageSource({ resource: image, scaleMode: 'nearest', alphaMode: 'premultiplied-alpha' });
  return Array.from({ length: frames }, (_, i) =>
    new Texture({
      source,
      frame: new Rectangle((i % columns) * w, Math.floor(i / columns) * h, w, h),
      defaultAnchor: { x: footX / w, y: footY / h },
    }),
  );
}
