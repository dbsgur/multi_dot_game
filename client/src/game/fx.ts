/** 이펙트 그림. 이름, 장수, 크기는 `client/art/README.md`의 표와 같다. */
export interface FxArt {
  /** 그림의 장수. */
  frames: number;
  /** 따로 정하지 않았을 때 보이는 시간. */
  ms: number;
  /** 캐릭터 밑의 바닥에 깐다. */
  floor?: true;
  /** 아래 가운데가 발밑인 그림. 나머지는 가운데가 기준이다. */
  stands?: true;
  /** 보이는 동안 이만큼마다 장을 넘기며 되풀이한다. 없으면 한 번만 넘긴다. */
  loopMs?: number;
  /** 앞 장을 이만큼씩 보이고 `at`번 장으로 머물다 마지막 장으로 끝낸다. */
  hold?: { at: number; stepMs: number };
}

const art = <K extends string>(table: Record<K, FxArt>) => table;

export const FX = art({
  slash: { frames: 4, ms: 200 },
  arc: { frames: 4, ms: 260 },
  line: { frames: 4, ms: 240 },
  line_tip: { frames: 4, ms: 240 },
  whirl_small: { frames: 4, ms: 280 },
  whirl: { frames: 4, ms: 320 },
  whirl_large: { frames: 4, ms: 420 },
  thrust: { frames: 3, ms: 160 },
  fist: { frames: 3, ms: 200 },
  arrow: { frames: 2, ms: 200, loopMs: 60 },
  bolt_fire: { frames: 3, ms: 200, loopMs: 60 },
  bolt_ice: { frames: 3, ms: 200, loopMs: 60 },
  bolt_orb: { frames: 3, ms: 200, loopMs: 60 },
  moon: { frames: 3, ms: 420, hold: { at: 1, stepMs: 60 } },
  hit: { frames: 3, ms: 180 },
  fire: { frames: 5, ms: 450 },
  ice: { frames: 4, ms: 2000, floor: true, hold: { at: 2, stepMs: 80 } },
  thunder: { frames: 4, ms: 360, stands: true },
  meteor: { frames: 5, ms: 750 },
  stone: { frames: 4, ms: 600, stands: true, hold: { at: 2, stepMs: 70 } },
  rain: { frames: 4, ms: 700 },
  quake: { frames: 4, ms: 480, floor: true },
  petals: { frames: 4, ms: 420 },
  poison: { frames: 4, ms: 480 },
  blood: { frames: 3, ms: 300 },
  dash: { frames: 3, ms: 240 },
  heal: { frames: 4, ms: 600 },
  mana: { frames: 4, ms: 600 },
  buff: { frames: 4, ms: 600 },
  debuff: { frames: 4, ms: 600 },
  guard: { frames: 3, ms: 1200, hold: { at: 1, stepMs: 90 } },
  shield: { frames: 3, ms: 1200, hold: { at: 1, stepMs: 90 } },
  taunt: { frames: 4, ms: 600 },
  stun: { frames: 3, ms: 1000, loopMs: 120 },
  slam: { frames: 4, ms: 520 },
  levelup: { frames: 4, ms: 900, stands: true },
  revive: { frames: 5, ms: 900, stands: true },

  // 필살기. 작은 그림을 옮기거나 이어 붙여 화면을 채운다. 범위가 정해진 염주의 손바닥만 한 장이다.
  crescent: { frames: 4, ms: 700 },
  cut: { frames: 4, ms: 640, floor: true },
  cut_tip: { frames: 4, ms: 640, floor: true },
  rend: { frames: 4, ms: 360 },
  fracture: { frames: 4, ms: 900, floor: true },
  fracture_tip: { frames: 4, ms: 900, floor: true },
  beam: { frames: 7, ms: 770 },
  beam_tip: { frames: 7, ms: 770 },
  crest: { frames: 7, ms: 770 },
  glint: { frames: 4, ms: 360 },
  pillar: { frames: 5, ms: 420 },
  pillar_top: { frames: 5, ms: 420 },
  volley: { frames: 5, ms: 600 },
  palm: { frames: 5, ms: 700 },
  venom_splash: { frames: 4, ms: 260, floor: true },
});

export type FxKind = keyof typeof FX;

/** 유성은 앞 두 장이 떨어지는 별이고 셋째 장부터 터진다. */
export const METEOR_FALL_MS = (FX.meteor.ms * 2) / FX.meteor.frames;

/** 시작한 지 `age`만큼 지났을 때 보일 장. `ms`는 전체 시간이다. */
export function frameAt(kind: FxKind, age: number, ms: number): number {
  const { frames, loopMs, hold }: FxArt = FX[kind];
  if (loopMs) return Math.floor(age / loopMs) % frames;
  if (hold) {
    if (age >= ms - hold.stepMs * 2) return frames - 1;
    return Math.min(hold.at, Math.floor(age / hold.stepMs));
  }
  return Math.min(frames - 1, Math.floor((age / ms) * frames));
}
