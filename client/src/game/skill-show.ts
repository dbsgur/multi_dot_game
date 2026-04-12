import type { Skill } from './data';
import type { EffectLook, Effects } from './effects';
import { FX, type FxKind, METEOR_FALL_MS } from './fx';
import { DELTA, type Pose, facing, turnFromLeft, turnFromRight } from './motion';
import { SHAKE_MS } from './stir';
import { ULTIMATES } from './ultimates';

/** 날아가는 것이 한 칸을 가는 시간. */
const FLIGHT_MS_PER_TILE = 26;
const FLIGHT_MIN_MS = 70;
/** 이어 때리는 그림 사이의 틈. 피해 숫자도 이만큼씩 늦게 뜬다. */
export const COMBO_GAP_MS = 70;
/** 뛰어들어 닿을 때까지의 시간. */
export const DASH_MS = 120;
/** 남의 필살기는 그 사람 둘레의 이만큼에만 그린다. 가운데에서 가장자리까지의 칸 수. */
const NEARBY = { x: 7, y: 5 };

/** 몬스터와 사람을 가리지 않고, 그림을 그릴 자리만 안다. */
interface Spot {
  x: number;
  y: number;
}

/** 스킬 하나를 쓴 순간. 시전자가 보이지 않으면 `caster`가 null이고, 가리킨 자리에 떨어지는 것만 그린다. */
export class Stage<Owner> {
  readonly dir: number;

  constructor(
    private readonly effects: Effects<Owner>,
    readonly skill: Pick<Skill, 'size' | 'range'>,
    private readonly caster: Owner | null,
    readonly from: Pose,
    readonly at: Spot,
    readonly now: number,
    readonly faint: boolean,
  ) {
    this.dir = facing(at.x - from.x, at.y - from.y, from.dir);
  }

  /** 필살기가 채울 넓이. 가운데에서 가장자리까지의 칸 수. */
  get reach(): { x: number; y: number } {
    return this.faint ? NEARBY : this.effects.view;
  }

  /** 움직임과 번쩍임을 줄여 그려야 하는지. */
  get calm(): boolean {
    return this.effects.view.calm;
  }

  /** `ms` 동안 땅을 어둡게 하고 `shakeIn` 뒤에 화면을 흔든다. 내 것일 때만. */
  stir(ms: number, shakePx: number, shakeIn: number): void {
    if (this.faint) return;
    const shakeAt = this.now + shakeIn;
    const end = Math.max(this.now + ms, shakeAt + SHAKE_MS);
    this.effects.stirs.push({ start: this.now, end, shakeAt, shakePx });
  }

  /** 가리킨 자리에. */
  place(kind: FxKind, delay = 0, look: EffectLook = {}, ms?: number): void {
    const { x, y } = this.at;
    this.effects.add(kind, this.now + delay, { x, y, faint: this.faint, ...look }, ms);
  }

  /** 가리킨 자리를 시전자 쪽에서 때린다. */
  strike(kind: FxKind, delay = 0, spin = 0, look: EffectLook = {}): void {
    if (!this.caster) return;
    const { turn, flipX } = turnFromLeft(this.dir);
    this.place(kind, delay, { turn: turn + spin, flipX, ...look });
  }

  /** 시전자가 선 자리에서 바라보는 쪽으로. */
  sweep(kind: FxKind, delay = 0, look: EffectLook = {}): void {
    if (!this.caster) return;
    const { x, y } = this.from;
    this.place(kind, delay, { x, y, ...turnFromLeft(this.dir), ...look });
  }

  /** 시전자를 따라다닌다. */
  wear(kind: FxKind, delay = 0): void {
    if (this.caster) {
      this.effects.add(kind, this.now + delay, { owner: this.caster, faint: this.faint });
    }
  }

  /** 시전자 둘레를 도는 베기. */
  around(kind: FxKind, delay = 0, flipX = false): void {
    if (this.caster) this.place(kind, delay, { flipX });
  }

  /** 앞으로 `tiles`칸을 잇는 직선. */
  line(tiles: number): void {
    if (!this.caster) return;
    const [dx, dy] = DELTA[this.dir]!;
    for (let step = 1; step <= tiles; step++) {
      const spot = { x: this.from.x + dx * step, y: this.from.y + dy * step };
      this.place(step === tiles ? 'line_tip' : 'line', step * 12, { ...spot, ...turnFromRight(dx, dy) });
    }
  }

  /** 가리킨 자리까지 날아간다. 닿을 때까지의 시간을 돌려준다. */
  fly(kind: FxKind, delay = 0): number {
    return this.launch(kind, this.at.x - this.from.x, this.at.y - this.from.y, delay);
  }

  /** 맞은 것을 뚫고 바라보는 쪽으로 `tiles`칸 끝까지 날아간다. 가리킨 자리를 지날 때까지의 시간을 돌려준다. */
  pierce(kind: FxKind, tiles: number, ms?: number): number {
    const [dx, dy] = DELTA[this.dir]!;
    const flight = this.launch(kind, dx * tiles, dy * tiles, 0, ms);
    return flight * Math.min(1, Math.hypot(this.at.x - this.from.x, this.at.y - this.from.y) / tiles);
  }

  /** `ms` 동안 날아가는 것이 지나간 자리에 남는 자취. */
  trail(ms: number): void {
    if (!this.caster) return;
    const [dx, dy] = [this.at.x - this.from.x, this.at.y - this.from.y];
    const tiles = Math.hypot(dx, dy);
    for (let step = 1; step < tiles; step++) {
      const spot = { x: this.from.x + (dx * step) / tiles, y: this.from.y + (dy * step) / tiles };
      this.place('line', (ms * step) / tiles, { ...spot, ...turnFromRight(dx, dy) });
    }
  }

  /** 가리킨 자리에서 가로와 세로로 떨어진 곳들에. */
  scatter(kind: FxKind, offsets: readonly (readonly [dx: number, dy: number])[], gapMs: number, delay = 0): void {
    offsets.forEach(([dx, dy], i) =>
      this.place(kind, delay + i * gapMs, { x: this.at.x + dx, y: this.at.y + dy }),
    );
  }

  private launch(kind: FxKind, dx: number, dy: number, delay: number, ms?: number): number {
    const tiles = Math.hypot(dx, dy);
    if (!this.caster || tiles === 0) return delay;
    const flight = ms ?? Math.max(FLIGHT_MIN_MS, tiles * FLIGHT_MS_PER_TILE);
    const { x, y } = this.from;
    this.place(kind, delay, { x, y, dx, dy, ...turnFromRight(dx, dy) }, flight);
    return delay + flight;
  }
}

export interface Show {
  /** 쓰는 순간의 그림. 돌려준 시간만큼 뒤에 맞은 것으로 보인다. */
  cast?(stage: Stage<unknown>): number | void;
  /** 가리킨 자리에서 (`dx`, `dy`)칸 떨어진 적에게 닿을 때까지 더 걸리는 시간. */
  lands?(stage: Stage<unknown>, dx: number, dy: number): number;
  /** 맞은 적마다의 그림. 정하지 않으면 `hit`. */
  struck?: FxKind;
  /** 맞았거나 효과가 걸린 적마다 한 번. */
  foe?: FxKind;
  /** 효과나 회복을 받은 사람마다 한 번. 시전자도 들어간다. */
  ally?: readonly FxKind[];
  /** 이어 때리는 사이의 틈. */
  gapMs?: number;
}

const spinning = (kind: FxKind, times: number, spread: number) => (stage: Stage<unknown>) => {
  for (let i = 0; i < times; i++) {
    // 가운데부터 좌우로 번갈아 벌어진다.
    const side = i % 2 === 0 ? 1 : -1;
    stage.strike(kind, i * COMBO_GAP_MS, side * Math.ceil(i / 2) * spread);
  }
};
const DIAGONALS = [[-1, -1], [1, 1], [1, -1], [-1, 1]] as const;
/** 독안개가 번지는 다섯 칸. 가운데부터 퍼진다. */
const MIASMA_SPOTS = [[0, 0], [-1, -1], [1, 1], [1, -1], [-1, 1]] as const;
/** 범위 7×7칸에 고르게 흩어진 여섯 칸. */
const STORM_SPOTS = [[0, 0], [-2, -1], [2, 1], [-1, 2], [1, -2], [3, -1]] as const;

const STORM_GAP_MS = 280;

const slash: Show = { cast: (stage) => stage.strike('slash') };
const dash: Show = { cast: () => DASH_MS };
const quakeAt: Show = { cast: (stage) => stage.place('quake'), foe: 'debuff' };

/** 스킬마다의 그림. `client/art/README.md`의 "스킬마다 어울리는 이펙트"와 같다. */
export const SHOWS: Readonly<Record<string, Show>> = {
  glaive_sweep: { cast: (stage) => stage.sweep('arc') },
  glaive_thrust: { cast: (stage) => stage.line(stage.skill.size) },
  glaive_whirl: { cast: (stage) => stage.around('whirl') },
  glaive_charge: dash,
  glaive_dragon: { cast: (stage) => stage.around('whirl_large') },
  glaive_ankle: { cast: (stage) => stage.sweep('arc'), foe: 'debuff' },
  glaive_spirit: { ally: ['buff'] },
  glaive_moon: { cast: (stage) => stage.pierce('moon', stage.skill.size, FX.moon.ms) },

  katana_draw: slash,
  katana_flurry: { cast: spinning('slash', 3, 0.6) },
  katana_step: {
    cast(stage) {
      stage.strike('slash', DASH_MS);
      return DASH_MS;
    },
  },
  katana_wound: { ...slash, foe: 'blood' },
  katana_flash: { cast: (stage) => stage.line(stage.skill.size) },
  katana_read: {},
  katana_petals: { cast: (stage) => stage.around('petals') },
  katana_void: { ally: ['buff'] },

  twin_strike: { cast: spinning('slash', 2, 0.8) },
  twin_dance: { cast: (stage) => stage.around('whirl_small') },
  twin_gale: {
    cast(stage) {
      stage.around('whirl');
      stage.around('whirl', COMBO_GAP_MS, true);
    },
  },
  twin_drain: { ...slash, foe: 'blood', ally: ['heal'] },
  twin_storm: { cast: spinning('slash', 6, 0.5) },
  twin_rhythm: { ally: ['buff'] },
  twin_cross: {
    cast(stage) {
      stage.sweep('arc');
      stage.sweep('arc', COMBO_GAP_MS, { flipY: true });
    },
    foe: 'blood',
  },
  twin_finale: {
    cast(stage) {
      stage.around('whirl');
      stage.around('petals', COMBO_GAP_MS);
    },
    ally: ['heal'],
  },

  great_bash: {},
  great_taunt: { cast: (stage) => stage.wear('taunt') },
  great_wall: { ally: ['guard'] },
  great_quake: quakeAt,
  great_ward: {},
  great_fist: { cast: (stage) => stage.strike('fist') },
  great_counter: {},
  great_unbroken: {},

  guard_slash: slash,
  guard_bash: {},
  guard_taunt: { cast: (stage) => stage.wear('taunt') },
  guard_charge: dash,
  guard_resolve: { ally: ['buff', 'guard'] },
  guard_stabs: {
    cast(stage) {
      for (let i = 0; i < 3; i++) stage.strike('thrust', i * COMBO_GAP_MS);
    },
  },
  guard_riposte: {},
  guard_crush: { ...slash, foe: 'debuff' },

  staff_fireball: {
    cast(stage) {
      const landsIn = stage.fly('bolt_fire');
      stage.place('fire', landsIn);
      return landsIn;
    },
  },
  staff_icebolt: { cast: (stage) => stage.fly('bolt_ice'), foe: 'debuff' },
  staff_thunder: { cast: (stage) => stage.place('thunder') },
  staff_frost_field: { cast: (stage) => stage.place('ice') },
  staff_meteor: {
    cast(stage) {
      stage.place('meteor');
      return METEOR_FALL_MS;
    },
  },
  staff_stone: { cast: (stage) => stage.place('stone'), foe: 'debuff' },
  staff_sea_of_fire: { cast: (stage) => stage.scatter('fire', DIAGONALS, 40) },
  staff_storm: {
    cast(stage) {
      stage.scatter('thunder', STORM_SPOTS, 40);
      stage.scatter('thunder', STORM_SPOTS.map(([dx, dy]) => [-dx, dy] as const), 40, STORM_GAP_MS);
    },
    gapMs: STORM_GAP_MS,
  },

  bow_aimed: { cast: (stage) => stage.fly('arrow') },
  bow_rapid: {
    cast(stage) {
      for (let i = 1; i < 3; i++) stage.fly('arrow', i * COMBO_GAP_MS);
      return stage.fly('arrow');
    },
  },
  bow_barrage: {
    cast(stage) {
      for (let i = 1; i < 8; i++) stage.fly('arrow', i * COMBO_GAP_MS);
      return stage.fly('arrow');
    },
  },
  bow_pin: { cast: (stage) => stage.fly('arrow') },
  bow_rain: { cast: (stage) => stage.place('rain') },
  bow_poison: { cast: (stage) => stage.fly('arrow'), foe: 'poison' },
  bow_hawkeye: { ally: ['buff'] },
  bow_heaven: {
    cast(stage) {
      const landsIn = stage.fly('arrow');
      stage.trail(landsIn);
      return landsIn;
    },
  },

  orb_inspire: { ally: ['buff'] },
  orb_weaken: { cast: (stage) => stage.fly('bolt_orb'), foe: 'debuff' },
  orb_barrier: {},
  orb_rift: { cast: (stage) => stage.fly('bolt_orb'), foe: 'debuff' },
  orb_tempo: { ally: ['buff'] },
  orb_flow: { ally: ['mana'] },
  orb_miasma: {
    cast(stage) {
      const landsIn = stage.fly('bolt_orb');
      stage.scatter('venom_splash', MIASMA_SPOTS, 30, landsIn);
      return landsIn;
    },
    foe: 'poison',
  },
  orb_nebula: { ally: ['buff', 'heal'] },

  beads_touch: { cast: (stage) => stage.place('heal') },
  beads_combo: { cast: spinning('fist', 3, 0.35) },
  beads_chant: { ally: ['heal'] },
  beads_circle: { ally: ['heal'] },
  beads_mercy: { cast: (stage) => stage.wear('revive'), ally: ['heal'] },
  beads_diamond_fist: { cast: (stage) => stage.strike('fist') },
  beads_diamond_body: { ally: ['guard'] },
  beads_hundred_eight: {
    cast(stage) {
      stage.around('whirl');
      stage.scatter('fist', [[-1, 0], [1, 1], [0, -1], [1, -1]], 60, 40);
    },
    ally: ['heal'],
  },

  // 이동 스킬. 자취는 옮겨 간 것을 안 때에 그린다.
  glaive_stride: dash,
  katana_glide: dash,
  twin_roll: dash,
  great_march: dash,
  guard_advance: dash,
  staff_blink: dash,
  bow_backstep: dash,
  orb_miststep: dash,
  beads_cloudstep: dash,

  ...ULTIMATES,
};

/** 기본 공격이 날아가는 무기. 나머지는 붙어서 때린다. */
const SHOTS: Readonly<Record<string, FxKind>> = { staff: 'bolt_fire', bow: 'arrow', orb: 'bolt_orb' };
const PUNCHES: readonly string[] = ['great_shield', 'beads'];

/** 기본 공격을 그리고, 맞은 것으로 보일 때까지의 시간을 돌려준다. */
export function showBlow(stage: Stage<unknown>, weapon: string): number {
  const shot = SHOTS[weapon];
  if (!shot) {
    stage.strike(PUNCHES.includes(weapon) ? 'fist' : 'slash');
    return 0;
  }
  const landsIn = stage.fly(shot);
  stage.place('hit', landsIn);
  return landsIn;
}
