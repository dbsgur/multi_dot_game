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

// 칼과 방패: 기마병의 넋이 화면을 가로질러 달린다.
const RIDE = { ms: 950, everyRow: 1.5, stagger: 6 };
const rideOf = ({ reach }: Cast) => ({ start: -reach.x - 3, tiles: reach.x * 2 + 6 + RIDE.stagger });

const guard: Show = {
  cast(stage) {
    const { from, reach } = stage;
    const { start, tiles } = rideOf(stage);
    stage.stir(1150, 2, 180);
    // 위에 있는 것부터 그려야 앞뒤가 맞는다.
    for (let row = 0, dy = -reach.y; dy <= reach.y + 1; row++, dy += RIDE.everyRow) {
      const x = from.x + start - ((row * 0.38) % 1) * RIDE.stagger;
      stage.place('cavalry', 0, { x, y: from.y + dy, dx: tiles }, RIDE.ms);
    }
  },
  lands: (stage, dx) => {
    const { start, tiles } = rideOf(stage);
    return Math.max(0, ((dx - start + RIDE.stagger / 2) / tiles) * RIDE.ms);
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

// 염주: 빛나는 손이 안에서 밖으로 두 겹 펼쳐진다.
const PALMS = [
  { far: 3.25, count: 6, delay: 0, tilt: 0 },
  { far: 7, count: 12, delay: 190, tilt: 0.26 },
];
const PALM = { gapMs: 22, strikesMs: 110 };

const beads: Show = {
  struck: 'fist',
  cast(stage) {
    const { from, faint } = stage;
    stage.stir(900, 2, PALM.strikesMs);
    for (const { far, count, delay, tilt } of faint ? PALMS.slice(0, 1) : PALMS) {
      for (let i = 0; i < count; i++) {
        const angle = (i / count) * Math.PI * 2 + tilt;
        // 손끝이 바깥을 본다.
        stage.place('palm', delay + i * PALM.gapMs, {
          x: from.x + Math.cos(angle) * far, y: from.y + Math.sin(angle) * far, turn: angle + Math.PI / 2,
        });
      }
    }
  },
  lands: (_, dx, dy) => (Math.hypot(dx, dy) <= 5 ? 0 : PALMS[1]!.delay) + PALM.strikesMs,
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
