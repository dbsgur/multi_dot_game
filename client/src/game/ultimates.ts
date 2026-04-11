import { FX } from './fx';
import { noise } from './noise';
import type { Show, Stage } from './skill-show';

type Cast = Stage<unknown>;
/** 가운데에서 떨어진 칸과, 시작할 때까지의 시간. */
type Beat = readonly [dx: number, dy: number, delay: number];

const PX_PER_TILE = 16;

/** 가장 가까운 것이 떨어질 때까지의 시간. 맞은 몬스터가 제 옆의 그림에 맞은 것으로 보인다. */
function nearestDelay(beats: readonly Beat[], dx: number, dy: number): number {
  let [best, shortest] = [0, Infinity];
  for (const [x, y, delay] of beats) {
    const far = (x - dx) ** 2 + (y - dy) ** 2;
    if (far < shortest) [best, shortest] = [delay, far];
  }
  return best;
}

/** 0, `step`, -`step`, 2`step`…. 가운데에서 `tall`까지를 채운다. `size`는 그림 하나의 높이. */
function rowsOf(tall: number, step: number, size: number, first = 0): number[] {
  const rows: number[] = [];
  for (let y = first; y - size / 2 <= tall; y += step) rows.push(...(y === 0 ? [0] : [-y, y]));
  return rows;
}

// 언월도: 큰 검기가 양옆으로 날아가고, 그 틈을 두 번째가 메운다.
const CRESCENT = { ms: 640, tiles: 10, step: 9, secondMs: 190 };
const crescentReach = ({ reach }: Cast) => reach.x + 3;

const glaive: Show = {
  cast(stage) {
    const { from, reach, faint } = stage;
    const far = crescentReach(stage);
    stage.stir(950, 2, 40);
    stage.around('whirl_large');
    const wave = (rows: readonly number[], delay: number) => {
      for (const dy of rows) {
        for (const side of [-1, 1]) {
          const at = { x: from.x + side, y: from.y + dy };
          const late = delay + Math.abs(dy) * 7;
          stage.place('crescent', late, { ...at, dx: side * far, flipX: side < 0 }, CRESCENT.ms);
        }
      }
    };
    const { step, tiles, secondMs } = CRESCENT;
    wave(rowsOf(reach.y, step, tiles), 0);
    if (!faint) wave(rowsOf(reach.y, step, tiles, step / 2), secondMs);
  },
  lands: (stage, dx, dy) => (Math.abs(dx) / crescentReach(stage)) * CRESCENT.ms + Math.abs(dy) * 7,
};

// 카타나: 화면을 가로지르는 한 줄을 긋고, 숨을 한 번 고른 뒤 모두 함께 베인다.
const CUT = { turn: -0.35, step: 46 / PX_PER_TILE, gapMs: 5, holdMs: 330 };

const katana: Show = {
  struck: 'blood',
  cast(stage) {
    const { from, reach } = stage;
    const [cos, sin] = [Math.cos(CUT.turn), Math.sin(CUT.turn)];
    // 줄이 화면을 벗어나는 데까지만 잇는다.
    const half = Math.min((reach.x + 2) / cos, (reach.y + 2) / Math.abs(sin));
    const last = Math.ceil(half / CUT.step);
    stage.stir(900, 3, CUT.holdMs);
    for (let i = -last; i <= last; i++) {
      const tip = Math.abs(i) === last;
      stage.place(tip ? 'cut_tip' : 'cut', (i + last) * CUT.gapMs, {
        x: from.x + cos * CUT.step * i,
        y: from.y + sin * CUT.step * i,
        turn: CUT.turn + (i === -last ? Math.PI : 0),
      });
    }
    stage.around('petals', CUT.holdMs);
    return CUT.holdMs;
  },
};

// 조선쌍칼: 온 화면의 여기저기를 벤다.
const REND = { every: 4.6, spreadMs: 480, bitesMs: 100 };

/** 칸을 나눠 하나씩 놓고 순서만 섞는다. 어디나 고르게 베인다. */
function rendsIn({ reach }: Cast): Beat[] {
  const [columns, rows] = [reach.x, reach.y].map((half) => Math.max(2, Math.round((half * 2) / REND.every)));
  return Array.from({ length: columns! * rows! }, (_, i) => {
    const across = ((i % columns!) + 0.5 + (noise(i, 1) - 0.5) * 0.6) / columns!;
    const down = (Math.floor(i / columns!) + 0.5 + (noise(i, 2) - 0.5) * 0.6) / rows!;
    return [(across * 2 - 1) * reach.x, (down * 2 - 1) * reach.y, noise(i, 3) * REND.spreadMs] as const;
  });
}

const twin: Show = {
  struck: 'blood',
  cast(stage) {
    const { from, calm } = stage;
    stage.stir(950, 1, REND.bitesMs);
    rendsIn(stage).forEach(([dx, dy, delay], i) => {
      if (calm && i % 3 !== 0) return;
      const lean = (i % 2 === 0 ? 1 : -1) * (0.45 + noise(i, 4) * 0.6);
      const turn = lean + (noise(i, 5) < 0.5 ? Math.PI : 0);
      stage.place('rend', delay, { x: from.x + dx, y: from.y + dy, turn });
    });
  },
  lands: (stage, dx, dy) => nearestDelay(rendsIn(stage), dx, dy) + REND.bitesMs,
};

// 큰 방패: 발밑에서 여덟 갈래로 땅이 갈라지고, 그 사이로 바위가 솟는다.
const CRACK = { ways: 8, tilt: 0.2, first: 2.5, step: 62 / PX_PER_TILE, gapMs: 35 };
const STONES = 14;

const great: Show = {
  cast(stage) {
    const { from, reach, faint } = stage;
    stage.stir(1250, 4, 60);
    stage.around('quake');
    for (let way = 0; way < CRACK.ways; way++) {
      const turn = (way / CRACK.ways) * Math.PI * 2 + CRACK.tilt;
      const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
      const half = Math.min((reach.x + 2) / Math.abs(cos), (reach.y + 2) / Math.abs(sin));
      const last = Math.max(1, Math.ceil((half - CRACK.first) / CRACK.step));
      for (let i = 0; i <= last; i++) {
        const far = CRACK.first + CRACK.step * i;
        const spot = { x: from.x + cos * far, y: from.y + sin * far };
        const flipY = (i + way) % 2 === 1;
        stage.place(i === last ? 'fracture_tip' : 'fracture', i * CRACK.gapMs, { ...spot, turn, flipY });
      }
    }
    for (let i = 0; !faint && i < STONES; i++) {
      const angle = (i / STONES) * Math.PI * 2;
      const far = 0.35 + noise(i, 6) * 0.6;
      const [dx, dy] = [Math.cos(angle) * far * reach.x, Math.sin(angle) * far * reach.y];
      stage.place('stone', 90 + crackMs(dx, dy), { x: from.x + dx, y: from.y + dy });
    }
  },
  lands: (_, dx, dy) => 60 + crackMs(dx, dy),
};

/** 땅이 갈라져 그곳까지 가는 데 걸리는 시간. */
function crackMs(dx: number, dy: number): number {
  return (Math.hypot(dx, dy) / CRACK.step) * CRACK.gapMs;
}

// 칼과 방패: 나를 가운데 두고 빛의 십자가 가로와 세로로 뻗고, 맞은 적마다 작은 십자가 꽂힌다.
/** 가운데 문장이 덮는 세 칸 밖부터 네 칸짜리 토막을 잇는다. 빛은 토막 하나를 `gapMs`에 지나며 번진다. */
const CROSS = { first: 3, step: 4, gapMs: 14 };
/** 움직임을 줄여 달라고 했으면 번지지 않고 한꺼번에 터진다. */
const crossGapMs = ({ calm }: Cast) => (calm ? 0 : CROSS.gapMs);
/** 가는 줄로 예고하다가 굵은 광선으로 터지는 때. 셋째 장이 시작하는 때다. */
const CROSS_BURSTS_MS = (FX.beam.ms * 2) / FX.beam.frames;
/** 오른쪽, 아래, 왼쪽, 위. 오른쪽을 보는 토막을 이 순서로 90도씩 돌린다. */
const ARMS = [[1, 0], [0, 1], [-1, 0], [0, -1]] as const;

const guard: Show = {
  struck: 'glint',
  cast(stage) {
    const { from, reach, faint } = stage;
    stage.stir(1000, 3, CROSS_BURSTS_MS);
    ARMS.forEach(([dx, dy], quarter) => {
      const half = dx ? reach.x : reach.y;
      // 내 것은 화면 밖까지 이어 끝이 보이지 않고, 남의 것은 뾰족한 끝 토막으로 맺는다.
      const count = Math.max(1, Math.ceil((half + (faint ? 0 : 1) - CROSS.first) / CROSS.step));
      for (let i = 0; i < count; i++) {
        const far = CROSS.first + CROSS.step * (i + 0.5);
        const spot = { x: from.x + dx * far, y: from.y + dy * far };
        const look = { ...spot, turn: (quarter * Math.PI) / 2, flipY: i % 2 === 1 };
        stage.place(faint && i === count - 1 ? 'beam_tip' : 'beam', i * crossGapMs(stage), look);
      }
    });
    stage.place('crest', 0, { x: from.x, y: from.y });
  },
  // 가운데에서 터진 빛이 그 적이 선 데까지 번진 때.
  lands(stage, dx, dy) {
    const past = Math.max(0, Math.hypot(dx, dy) - CROSS.first) / CROSS.step;
    return CROSS_BURSTS_MS + past * crossGapMs(stage);
  },
};

// 지팡이: 대상 둘레 여덟 칸의 아홉 자리에 벼락 기둥이 차례로 내리꽂힌다.
const PILLARS: readonly Beat[] = [
  [0, -7, 340], [-6, -4, 120], [6, -3, 180], [0, 0, 0], [-8, 1, 380], [8, 2, 420], [-4, 5, 240], [5, 5, 300],
  [1, 7, 460],
];
/** 기둥 한 토막의 높이. 칸. */
const PILLAR_TILES = 4;
/** 예고가 끝나고 내리치는 때. */
const PILLAR_FALLS_MS = 90;

const staff: Show = {
  cast(stage) {
    const { at, from, reach, faint } = stage;
    stage.stir(1000, 3, PILLAR_FALLS_MS);
    for (const [dx, dy, delay] of PILLARS) {
      const spot = { x: at.x + dx, y: at.y + dy };
      if (faint) {
        stage.place('thunder', delay, spot);
        continue;
      }
      // 화면 위 끝까지 잇는다.
      const top = from.y - reach.y - 1;
      for (let y = spot.y - PILLAR_TILES; y > top - PILLAR_TILES; y -= PILLAR_TILES) {
        stage.place('pillar_top', delay, { x: spot.x, y });
      }
      stage.place('pillar', delay, spot);
    }
  },
  lands: (_, dx, dy) => nearestDelay(PILLARS, dx, dy) + PILLAR_FALLS_MS,
};

// 활: 대상 둘레 여덟 칸에 화살이 쏟아진다.
const VOLLEY = { side: 6, every: 46 / PX_PER_TILE, spreadMs: 460, sticksMs: 170 };
const VOLLEYS: readonly Beat[] = Array.from({ length: VOLLEY.side ** 2 }, (_, i) => {
  const { side, every, spreadMs } = VOLLEY;
  const place = (index: number, salt: number) => (index - (side - 1) / 2) * every + (noise(i, salt) - 0.5) * 0.8;
  return [place(i % side, 7), place(Math.floor(i / side), 8), noise(i, 9) * spreadMs] as const;
});

const bow: Show = {
  cast(stage) {
    const { at, faint } = stage;
    stage.stir(1050, 1, VOLLEY.sticksMs);
    VOLLEYS.forEach(([dx, dy, delay], i) => {
      if (!faint || i % 4 === 0) stage.place('volley', delay, { x: at.x + dx, y: at.y + dy });
    });
  },
  lands: (_, dx, dy) => nearestDelay(VOLLEYS, dx, dy) + VOLLEY.sticksMs,
};

// 염주: 둘레 여덟 칸을 덮는 손바닥 하나가 내려찍는다.
/** 비치던 손이 또렷해지며 땅에 닿는 때. 둘째 장이 시작하는 때다. */
const PALM_STRIKES_MS = FX.palm.ms / FX.palm.frames;

const beads: Show = {
  struck: 'fist',
  cast(stage) {
    const { x, y } = stage.from;
    stage.stir(900, 3, PALM_STRIKES_MS);
    stage.place('palm', 0, { x, y });
  },
  lands: () => PALM_STRIKES_MS,
};

/** 필살기 아홉의 그림. 독의 비가 내리는 모습은 상태를 보고 `render/rain-layer.ts`가 그린다. */
export const ULTIMATES: Readonly<Record<string, Show>> = {
  glaive_ultimate: glaive,
  katana_ultimate: katana,
  twin_ultimate: twin,
  great_ultimate: great,
  guard_ultimate: guard,
  staff_ultimate: staff,
  bow_ultimate: bow,
  orb_ultimate: { struck: 'poison' },
  beads_ultimate: beads,
};
