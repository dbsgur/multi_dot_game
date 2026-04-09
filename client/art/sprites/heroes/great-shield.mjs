import { sprite } from '../../lib/canvas.mjs';
import { SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 큰 방패: 뿔 달린 치우 투구와 두꺼운 쇠 어깨. 몸집이 한 칸 가득 넓고 손은 무쇠 건틀릿이다. */
const C = {
  ...SKIN,
  l: 'paper2', M: 'stone3', m: 'stone2', n: 'stone1', N: 'ink3',
  g: 'gold2', G: 'gold3', o: 'gold1', r: 'red2', R: 'red3', d: 'red1',
  b: 'wood2', B: 'wood3', D: 'wood1',
  p: 'stone1', P: 'ink3', k: 'ink3', K: 'ink2', h: 'ink2', H: 'ink3',
};
const draw = (rows) => sprite(rows, C);

const HELM = [
  '..G..........g..',
  '..GG..rRr...gg..',
  '..GGg.MMm..ggo..',
  '...GgMMmmmmgo...',
  '...lMMmmmmmmn...',
  '..lMMmmmmmmmnn..',
  '..MMmmmmmmmmnn..',
  '..gGGGgrrggggo..',
];
const head = {
  down: draw([
    ...HELM,
    '..mnLsssssSnmn..',
    '..mnLesssseSnn..',
    '..mnLesssseSnn..',
    '..mncsssssscnn..',
    '...nnssssSSnn...',
  ]),
  up: draw([
    ...HELM.slice(0, 7),
    '..gGGGgggggggo..',
    '..MMmmmmmmmmnn..',
    '..mnmnmnmnmnnn..',
    '..MMmmmmmmmmnn..',
    '...nmnmnmnmnn...',
    '....rrrrrrdd....',
  ]),
  side: draw([
    '..G.............',
    '..GG....rRr.....',
    '...GG...MMm.....',
    '...oGG.Mmmmm....',
    '....oGGmmmmmn...',
    '...MMogmmmmmnn..',
    '..MMmmmmmmmmnn..',
    '..gGGGggggggoo..',
    '..LLssSmmmmmnn..',
    '..LessSmnmnmnn..',
    '..LessSmmmmmnn..',
    '..scssSnmnmnnn..',
    '...sssSSnnnnn...',
  ]),
};

const HEAVY = {
  down: [
    '..lMMmbbbbmmnn..',
    '.lMMmmbBbbmmmnn.',
    '.MmmmnBBbbDmmnn.',
    '.nnnnDBbbbDnnnn.',
    '.MmmnggGGggDmmn.',
    '.MmmnBbDbbDDmmn.',
    '..nn.BbDbbDD.nn.',
  ],
  downSwing: [
    '..lMMmbbbbmmnn..',
    '.lMMmmbBbbmmmnn.',
    '.MmmmnBBbbDmmnn.',
    '.nnnnDBbbbDnnnn.',
    '.MmmnggGGggDnnn.',
    '..nnnBbDbbDDmmn.',
    '....BBbDbbDDmmn.',
  ],
  up: [
    '...lMmmmmmmnn...',
    '..lMmbbbbbbmnn..',
    '..MmnBbbbbbDmn..',
    '..nnnBbbbbbDnn..',
    '..MmnggGGggDmn..',
    '..MmnBbbDbbDmn..',
    '...n.BbbDbbDn...',
  ],
  upSwing: [
    '...lMmmmmmmnn...',
    '..lMmbbbbbbmnn..',
    '..MmnBbbbbbDmn..',
    '..nnnBbbbbbDnn..',
    '..MmnggGGggDmn..',
    '...nnBbbDbbDmn..',
    '....BBbbDbbDmn..',
  ],
  side: [
    '....lMMmmmnn....',
    '...BlMMmmmnnD...',
    '...BMMmmmmnnD...',
    '...BbnnnnnnbD...',
    '...ggMmmngggo...',
    '...BbMmmnbbDD...',
    '...BbbnnbbbDD...',
  ],
};
HEAVY.sideForward = HEAVY.side;
HEAVY.sideBack = HEAVY.side;
const figure = { body: drawAll(HEAVY, C), legs: legsOf(C) };

const T = {
  l: 'wood5', M: 'stone3', m: 'stone2', n: 'stone1', N: 'ink3', r: 'red2', R: 'red3', d: 'red1', D: 'red0',
  g: 'gold2', G: 'gold3', o: 'gold1', x: 'paper3', X: 'paper1', e: 'ink',
};
const iron = (rows) => sprite(rows, T);
/** 치우 얼굴을 그린 장방패. 턱 밑에서 발끝까지 몸을 다 가린다. */
const shield = iron([
  '.MMMMMMMMMM.',
  'MGGRrrrrGGdN',
  'MrrGGrrGGrdN',
  'MrxxerrexxdN',
  'MRrrrGgrrrdN',
  'MrxrggggorxN',
  'MxxxXxxXxxxN',
  'MdxXddddXxDN',
  'MddddddddDDN',
  'nddddddddDDN',
  '.nNNNNNNNNN.',
]);
/** 옆으로 설 때 비스듬히 보이는 방패. 폭이 줄어도 얼굴 그림은 알아볼 수 있다. */
const shieldSide = iron([
  '.MMMMMM.',
  'MGRrrGdN',
  'MrGGrrdN',
  'MxerrxdN',
  'MRrGgrdN',
  'MxggorxN',
  'MxxXxxxN',
  'MdXdddDN',
  'nddddDDN',
  '.nNNNNN.',
]);
/** 등 뒤에서 본 방패. 굽은 판의 가장자리가 어깨 위로 솟는다. */
const shieldEdge = iron([
  '..MM.',
  '.MRdn',
  'MrrdN',
  'MGrdN',
  'MxrdN',
  'MgrdN',
  'MGrdN',
  'MxxdN',
  'MxrdN',
  'MgrdN',
  'MrrdN',
  'MrddN',
  '.nddN',
  '..nN.',
]);
const gauntlet = iron(['gGgo', 'MMmn', 'mNmN', '.nn.']);
const punchSide = iron(['.MMm..gg..', 'MMmmnmGoMm', 'mNmNnmgomn', 'mmmmnnGonn', '.nnn..oo..']);
const punchFront = iron(['..MMMMm..', '.MMmMmmn.', 'MNmNmNmnN', 'MmmmmmmnN', 'mmmmmmnNN', '.nnnnNNN.', '..gGGgo..']);

export const greatShieldHero = {
  ...walk((facing, step, bob) => {
    // 정면에서는 방패가 턱까지 올라온다. 머리를 숙이면 눈이 가려지므로 대신 방패와 주먹이 흔들린다.
    const nod = facing === 'down' ? 0 : bob;
    const body = inked(...torso(figure, facing, step), [head[facing], 0, 1 + nod]);
    if (facing === 'up') {
      return [
        armed([shieldEdge, 0, 9 + bob]),
        inked(...torso(figure, 'up', step, 1), [head.up, 1, 1 + bob]),
        armed([gauntlet, 11, 18 + bob]),
      ];
    }
    if (facing === 'side') return [body, armed([shieldSide, 0, 14])];
    return [body, armed([gauntlet, 1, [18, 17, 19][step]]), armed([shield, [3, 3, 2][step], 13])];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([shield, 11, 11]),
      armed([punchFront, 0, 16]),
    ),
    up: strike(
      armed([punchFront.flipY(), 8, 1]),
      inked(...torso(figure, 'up', 1), [head.up, -2, 2]),
      armed([shieldEdge, -3, 9]),
    ),
    side: strike(
      armed([shield, 8, 11]),
      inked([figure.legs.lunge, 1, 21], [figure.body.side, 1, 14], [head.side, 0, 1]),
      armed([punchSide, -8, 15]),
    ),
  },
};
