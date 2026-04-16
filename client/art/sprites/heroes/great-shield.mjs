import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { inked, strike, walk } from './figure.mjs';

/**
 * 방패 한가운데에 새긴 무늬 여섯 칸 넉 줄. G g o는 테의 색, x는 흰빛, e는 검은빛, r R은 끈의 색이다.
 * 아이템 아이콘의 무늬를 따른다: 징, 치우 얼굴, 십자, 날개, 연꽃, 불꽃, 해골, 별, 일식.
 */
const EMBLEMS = {
  stud: ['......', '..Gg..', '..go..', '......'],
  hammer: ['GGGGGG', 'gGGGGg', '..Gg..', '..Gg..'],
  face: ['Ge..eG', '.xe.ex', '..GG..', 'xGxxGx'],
  horned: ['G....G', 'xeGGex', '.GGGG.', 'x.xx.x'],
  ring: ['.GGGG.', 'Gg..gG', 'Gg..gG', '.gggg.'],
  cross: ['..xx..', 'xxxxxx', '..xx..', '..xx..'],
  wings: ['x....x', 'xx..xx', '.xGGx.', '..Gg..'],
  lotus: ['..RR..', '.RrrR.', 'RrGGrR', '.gGGg.'],
  flame: ['..r...', '.rR.r.', 'rRGRRr', 'rRGGRr'],
  skull: ['.xxxx.', 'xexxex', 'xxxxxx', '.x.x.x'],
  star: ['..xx..', 'xxGGxx', '.xGGx.', 'x....x'],
  eclipse: ['.GGGG.', 'GeeeeG', 'GeeeeG', '.gGGg.'],
};
/** 옆으로 설 때 보이는 무늬의 가운데 석 칸. */
const narrow = (rows) => rows.map((row) => row.slice(1, 3) + row.slice(4, 5));

/** 큰 방패를 든 자세: 몸을 다 가리는 장방패를 앞에 세우고, 건틀릿 낀 주먹으로 친다. */
const forge = forged(({ blade, trim, wrap, face, emblem }) => {
  const legend = {
    M: face[0], m: face[1], n: face[2], N: face[3], g: trim[1], G: trim[0], o: trim[2],
    x: 'paper3', e: 'ink', r: wrap[1], R: wrap[0], P: blade[1], p: blade[2], q: blade[3],
  };
  const iron = (rows) => sprite(rows, legend);
  const mark = EMBLEMS[emblem];
  /** 테를 두르고 무늬를 새긴 장방패. 목 아래에서 발끝까지 몸을 다 가린다. */
  const shield = iron([
    '.gGGGGGGGGg.',
    'gMMmmmmmmmno',
    'GMmmmmmmmmno',
    'GmmmmmmmmmNo',
    'GmmmmmmmmmNo',
    'GmmmmmmmmmNo',
    'GmmmmmmmmmNo',
    'gmnmmmmmnnNo',
    'onNNNNNNNNNo',
    '.oooooooooo.',
  ]).map(mark, legend, 3, 3);
  /** 옆으로 설 때 비스듬히 보이는 방패. */
  const shieldSide = iron([
    '.gGGGGg.',
    'gMMmmmno',
    'GMmmmmno',
    'GmmmmmNo',
    'GmmmmmNo',
    'GmmmmmNo',
    'GmmmmmNo',
    'gmnmmnNo',
    'onNNNNNo',
    '.oooooo.',
  ]).map(narrow(mark), legend, 2, 3);
  const punchFront = iron(['..PPPPp..', '.PPpPppq.', 'PNpNpNpqN', 'PpppppqqN', 'ppppppqNN', '.qqqqNNN.', '..gGGgo..']);
  return {
    shield,
    shieldSide,
    /** 등 뒤에서 본 방패. 굽은 판의 가장자리가 어깨 위로 솟는다. */
    shieldEdge: iron([
      '..GG.', '.GMno', 'GMmno', 'GMmno', 'GmmNo', 'GgmNo', 'GMmNo', 'GmmNo', 'GgmNo', 'GMmNo', 'GmmNo', 'gmnNo', '.gnNo', '..oo.',
    ]),
    gauntlet: iron(['gGgo', 'PPpq', 'pNpN', '.qq.']),
    punchSide: iron(['.PPp..gg..', 'PPppqpGoPp', 'pNpNqpgopq', 'ppppqqGoqq', '.qqq..oo..']),
    punchFront,
    punchUp: punchFront.flipY(),
  };
});

export function greatShieldRig(person, arms) {
  const { armed } = arms;
  const { shield, shieldSide, shieldEdge, gauntlet, punchSide, punchFront, punchUp } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      // 정면에서는 방패가 목까지 올라온다. 머리를 숙이면 입이 가려지므로 대신 방패와 주먹이 흔들린다.
      const nod = facing === 'down' ? 0 : bob;
      if (facing === 'up') {
        return [
          armed([shieldEdge, 0, 9 + bob]),
          inked(...person.parts('up', step, { dx: 1, bob })),
          armed([gauntlet, 11, 18 + bob]),
        ];
      }
      const body = inked(...person.parts(facing, step, { bob: nod }));
      if (facing === 'side') return [body, armed([shieldSide, 0, 14])];
      return [body, armed([gauntlet, 1, [18, 17, 19][step]]), armed([shield, [3, 3, 2][step], 14])];
    }),
    attack: {
      down: strike(inked(...person.parts('down', 0)), armed([shield, 11, 12]), armed([punchFront, 0, 16])),
      up: strike(
        armed([punchUp, 8, 1]),
        inked(...person.parts('up', 1, { headX: -2, headY: 2 })),
        armed([shieldEdge, -3, 9]),
      ),
      side: strike(
        armed([shield, 8, 12]),
        inked(...person.parts('side', 0, { pose: { legs: ['lunge', 1], body: ['side', 1] }, headX: 0, headY: 1 })),
        armed([punchSide, -8, 15]),
      ),
    },
  };
}
