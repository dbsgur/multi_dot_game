// 모든 그림이 같이 쓰는 색. 해 질 녘 먹과 한지 느낌이라 채도를 낮추고 어두운 쪽을 보라로 기울였다.
export const PALETTE = {
  ink: '#1d1a26',
  ink2: '#312c3d',
  ink3: '#4b4557',
  stone1: '#686270',
  stone2: '#8b8487',
  stone3: '#b1a89f',
  paper1: '#d2c5ad',
  paper2: '#ece0c5',
  paper3: '#fbf5e3',

  leaf0: '#2a353b',
  leaf1: '#3c4f49',
  leaf2: '#536955',
  leaf3: '#6b7f60',
  leaf4: '#8a9a6f',
  leaf5: '#b1b78a',

  wood0: '#3b282b',
  wood1: '#583f3b',
  wood2: '#7d604f',
  wood3: '#a08062',
  wood4: '#c0a37d',
  wood5: '#dfc89f',

  straw1: '#84744d',
  straw2: '#a08f5b',
  straw3: '#c0ad70',

  red0: '#58242f',
  red1: '#8c3739',
  red2: '#c05a46',
  red3: '#e08d64',

  gold1: '#c48434',
  gold2: '#e8b650',
  gold3: '#f9e294',

  blue0: '#252d48',
  blue1: '#3a4666',
  blue2: '#516888',
  blue3: '#7a98ae',
  blue4: '#aecdd1',
  blue5: '#ddede6',

  plum0: '#32253e',
  plum1: '#533f69',
  plum2: '#7d6498',
  plum3: '#ae93bd',

  rose1: '#b66779',
  rose2: '#dd9da0',

  skin1: '#b87a5b',
  skin2: '#dea67e',
  skin3: '#f3cea6',

  jade1: '#2d6562',
  jade2: '#519886',
  jade3: '#92cfad',
};

// 위 색에 투명도만 얹은 것. 그림자와 이펙트에만 쓴다.
export const VEILS = {
  shadowSoft: ['ink', 0.22],
  shadow: ['ink', 0.4],
  mist: ['paper3', 0.45],
  emberVeil: ['red2', 0.32],
  emberVeilDeep: ['red1', 0.5],
  goldVeil: ['gold3', 0.45],
  frostVeil: ['blue4', 0.35],
  jadeVeil: ['jade3', 0.45],
};

const RAMPS = [
  ['ink', 'ink2', 'ink3', 'stone1', 'stone2', 'stone3', 'paper1', 'paper2', 'paper3'],
  ['leaf0', 'leaf1', 'leaf2', 'leaf3', 'leaf4', 'leaf5'],
  ['wood0', 'wood1', 'wood2', 'wood3', 'wood4', 'wood5'],
  ['wood1', 'straw1', 'straw2', 'straw3'],
  ['blue0', 'blue1', 'blue2', 'blue3', 'blue4', 'blue5'],
  ['plum0', 'plum1', 'plum2', 'plum3'],
  ['red0', 'red1', 'red2', 'red3'],
];

const names = ['transparent', ...Object.keys(PALETTE), ...Object.keys(VEILS)];
const index = new Map(names.map((name, i) => [name, i]));

export function colorIndex(name) {
  const i = index.get(name);
  if (i === undefined) throw new Error(`palette: unknown colour "${name}"`);
  return i;
}

const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

export const RGBA = [
  [0, 0, 0, 0],
  ...Object.values(PALETTE).map((hex) => [...rgb(hex), 255]),
  ...Object.values(VEILS).map(([base, alpha]) => [...rgb(PALETTE[base]), Math.round(alpha * 255)]),
];

const darker = new Map();
for (const ramp of RAMPS) {
  ramp.forEach((name, i) => {
    if (!darker.has(colorIndex(name))) darker.set(colorIndex(name), colorIndex(ramp[Math.max(0, i - 1)]));
  });
}

export const darkerIndex = (i) => darker.get(i) ?? i;
