import { Canvas } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';

/** 글자 그림. 오른쪽 빈칸은 적지 않아도 된다. */
function dots(rows, legend) {
  const width = Math.max(...rows.map((row) => row.length));
  return new Canvas(width, rows.length).map(rows.map((row) => row.padEnd(width, '.')), legend);
}

/** 그림을 얹는다. rim을 주면 이미 그린 몸과 겹치는 둘레에만 어두운 한 칸을 둘러 앞뒤를 가른다. */
function place(canvas, [part, dx, dy, rim]) {
  if (rim) {
    const ring = new Canvas(part.width + 2, part.height + 2).blit(part, 1, 1).outline(rim);
    for (let y = 0; y < ring.height; y++) {
      for (let x = 0; x < ring.width; x++) {
        if (ring.get(x, y) && canvas.get(x + dx - 1, y + dy - 1)) canvas.set(x + dx - 1, y + dy - 1, ring.get(x, y));
      }
    }
  }
  return canvas.blit(part, dx, dy);
}

const assemble = (width, height, ...parts) => parts.reduce(place, new Canvas(width, height)).outline('ink');

const UNICORN = {
  W: 'paper3', w: 'paper2', g: 'paper1', G: 'stone3', s: 'stone2', k: 'ink',
  M: 'plum3', m: 'plum2', n: 'plum1', H: 'gold3', h: 'gold2', o: 'gold1',
};
const horse = (rows) => dots(rows, UNICORN);
const unicornHorn = horse([
  'H.....',
  'Hh....',
  '.ho...',
  '.HHo..',
  '..hho.',
  '..HHho',
  '...hho',
]);
const unicornHead = horse([
  '........w',
  '.......gW..MM',
  '......MwWMMMMm',
  '....WWMMWwMMMmm',
  '...WWWWMWWwmMMMm',
  '..WWWWkkWWwgMMMm',
  '..WWWWkkWWWgmMMMm',
  '.WWWWWWWWWWgwMMMMm',
  'WWWWWWWWWWgGwmMMMm',
  'WkWWWWwwwgGWWwmMMMm',
  'wWWWwg.GGGWWWwgMMMn',
  '.wgg....WWWWWWwmMMMm',
  '........WWWWWWwgmMMn',
  '.......WWWWWWWwwgmMm',
  '..................m',
]);
const unicornBody = horse([
  '.......WW.WWWWw',
  '..WWWWWWWWWWWWw',
  '.WWWWWWWWWWWWWwg',
  '.WWWWWWWWWWWWWwg',
  '.WWWWWwWWWWWWWwg',
  '.wWWWWwwwwWWWWwg',
  '..wWWwgGGgwWWwgG',
]);
const unicornTail = [
  horse([
    '..MMM',
    '.MMMMm',
    'MMnmMMm',
    'MnnnMMm',
    '..nnMMm',
    '..nmMMm',
    '...MMMm',
    '..mMMmn',
    '..mMMm',
    '..mMMMm',
    '...mMMm',
    '....mMn',
    '.....n',
  ]),
  horse([
    '..MMM',
    '.MMMMm',
    'MMnmMMm',
    'MnnnMMm',
    '..nmMMm',
    '..nnMMm',
    '...mMMm',
    '...mMMm',
    '...mMMm',
    '..mMMmn',
    '..mMmn',
    '...mn',
  ]),
];
const unicornLegs = [
  horse([
    '..WWWwGs..sGWWWWwg',
    '..WWWwGs...GgWWWwg',
    '...WWw.Gs..G.WWwg',
    '...WWw.Gs..Gs.WWw',
    '...WWg.Gs..Gs..WWg',
    '..WWwg.Gs..Gs.WWwg',
    '..hhoo.oo..oo.hhoo',
  ]),
  horse([
    '.WWWWwgG..sGgWWWwg',
    'WWWWWgsGs.GG.WWWwg',
    'WWwg...GsGs...WWwg',
    'wWg....GsGs....WWg',
    '.WWg...GsGs....WWwg',
    '..hoo..Gs.Gs....WWg',
    '.......oo.oo...hhoo',
  ]),
];
const unicorn = [0, 1].map((n) =>
  assemble(
    28, 28,
    [unicornTail[n], 20, 10],
    [unicornLegs[n], 7, 20],
    [unicornBody, 7, 13],
    [unicornHead, 1, 4 + n],
    [unicornHorn, 2, 1 + n],
  ),
);

const COCKATRICE = {
  C: 'red3', c: 'red2', d: 'red1', D: 'red0', G: 'gold3', g: 'gold2', o: 'gold1', B: 'wood5', b: 'wood3',
  k: 'ink', y: 'gold3', Y: 'paper3', J: 'jade3', j: 'jade2', i: 'jade1', n: 'leaf0',
};
const fowl = (rows) => dots(rows, COCKATRICE);
const cockatriceHead = fowl([
  '...c...c',
  '..Cc..Cc...c',
  '..CccCCccccd',
  '...CccCcccd',
  '...cgggggcd',
  '..GGgggggoo',
  '.BGkkkkDggoo',
  'BBGkYykDggoo',
  'BBBkyykDGgoo',
  'b.bdDDdGGgoo',
  '.bbccdGGggoo',
  '...ccdGGgGgoo',
  '...cdGGgGggogo',
  '....GGgGgoggo.o',
  '...GGgoGgo.go',
  '....g..go..o',
]);
const cockatriceBody = fowl([
  '..dddddddd',
  '.cdddddddddd',
  'ccddddddddddd',
  'ccdcddcddcdddD',
  'cddddddddddDDD',
  'cdddcddcddDDDD',
  '.dddddddddDDD',
  '..ddDDDDDDDD',
  '...DDDDDDD',
]);
const cockatriceLegs = [
  fowl([
    '...cddD..dDD',
    '....dD...DD',
    '....go...oo',
    '....go...oo',
    '....go...oo',
    '...ggoo.oooo',
    '..g.g.oo.o.o',
  ]),
  fowl([
    '..cddD...dDD',
    '..ddD.....DD',
    '..go......oo',
    '.go......oo',
    '.go......oo',
    'ggoo....oooo',
    '.g.oo..o.o.o',
  ]),
];
const cockatriceWing = [
  fowl([
    '......J',
    '.....JjJJ',
    '.....jJniJJJ',
    '....JjJjniin',
    '....JnjJjni',
    '...JjnijJni',
    '...JniijnJn',
    '..JjniiJjnJj',
    '..JnniijJnnJ',
    '.Jjnniinjnn',
    '.Jnni.ijJn',
    'Jjnn...Jn',
    'Jjn....J',
  ]),
  fowl([
    '......J',
    '.....JjJJJ',
    '....JjJjniJJ',
    '...JjnJJjnii',
    '..JjnijnJJj',
    '..JnniijnnJJ',
    '.JjnniiJjnnJ',
    '.JnniinjJnn',
    'JjnnijnnJn',
    'Jjnni..jJn',
    'Jjn.....J',
  ]),
];
const cockatriceTail = [
  fowl([
    '....Jji',
    '...JjiJjj',
    '....i..iJj',
    '.......ijj',
    '.......iJj',
    'j.....iijj',
    'JjJ..iiJj',
    'jJjjJjjji',
    'ijjJjjJi',
    '.iiiiii',
  ]),
  fowl([
    '.....Jji',
    '....JjiJj',
    '...ji..iJj',
    '.......ijj',
    '.......iJj',
    'j.....iijj',
    'JjJ..iiJj',
    'jJjjJjjji',
    'ijjJjjJi',
    '.iiiiii',
  ]),
];
const cockatrice = [0, 1].map((n) =>
  assemble(
    24, 26,
    [cockatriceTail[n], 13, 14],
    [cockatriceWing[n], 11, 1 + n * 3],
    [cockatriceLegs[n], 3, 18],
    [cockatriceBody, 4, 11],
    [cockatriceHead, 1, 1 + n],
  ),
);

const LION = {
  s: 'blue4', S: 'stone3', M: 'stone1', N: 'ink3', H: 'gold3', F: 'gold1', f: 'skin1', d: 'wood2', e: 'wood1',
  W: 'paper2', w: 'paper1', k: 'ink', y: 'gold3', n: 'ink2', m: 'red0', t: 'paper3', u: 'wood5', U: 'wood2', r: 'red2', R: 'red1', p: 'paper3',
};
const lion = (rows) => dots(rows, LION);
const lionHead = lion([
  '.......sM..sM',
  '....sM.SMNSSMNsM',
  '.s..SSMSSMNSMNSM',
  '.SM.SSMNSMNSMNSMN.s',
  '..SMNSMNNSNNSMNMNSM',
  '...MNNFFFFFNNNMNSMN',
  's.SMNFFHFFFFfNNSMN',
  'SSSNkFFFFfFFkNNSMN',
  '.SMNykkFfFkkyfNNNS',
  '..NNyyykFkyyyfNSSSM',
  '..NNFFfFFFfFFfNSSMN',
  '.sSNWWnnnWWFfNNSMN',
  'SSMWWWWnWWWWfNNMNs',
  '.MNWkWkkkWkWdNSSSM',
  '..NWWtWmWtWwNNSSMN',
  '..sNwWWWWwNNNSSMN',
  '...SMNwwNNSMNSMN',
  '....M.NSM.SM..M',
]);
const lionBody = lion([
  '..FFFFFFFFF....',
  'FFFFFFFFFFFFH..',
  'ffffffffFFFFHH.',
  'fffffffffffFFFf',
  'ffffffffffFFFFf',
  'fffffffffffFFFd',
  'dffffffdfffFFfd',
  'ddfffffddffffdd',
  '.ddddddddddffd.',
]);
const lionLegs = [
  lion([
    '..FFffd.eeeedffFfdd',
    '..Ffffd.dde.dfFffd',
    '..Ffffd.dde.e.Ffd',
    '..FFffd.dde.e.Fffd',
    '..FFffd.dde.d.FFffd',
    '.FHFFfd.ddd.dFHFffd',
    '.wFwFwd.ddd.dwFwFwd',
  ]),
  lion([
    '.FFffd..eeeeedFfddd',
    '.FFffd..dde.edfFffd',
    'FFffd...dde..e.Fffd',
    'FFffd..dde..dde.Ffd',
    'FFffd..dde..dde.Fffd',
    'HFFfd.ddd..ddd.FHFfd',
    'FwFwd.ddd..ddd.wFwFd',
  ]),
];
const lionTail = [
  lion([
    '.sSs',
    'sSSMN',
    '.SMMN',
    '..MNN',
    '...Ff',
    '...Ff',
    '...Ff',
    '...Ff',
    '..FFf',
    '.FFFf',
    'FFff',
    'Fff',
  ]),
  lion([
    '..sSs',
    '.sSSMN',
    '..SMMN',
    '...MN',
    '...Ff',
    '..FFf',
    '..FF',
    '..FFf',
    '..FFf',
    '.FFFf',
    'FFff',
  ]),
];
/** 갈기에 비스듬히 박힌 화살. 깃은 끝에만 두 줄이다. */
const lionArrow = lion([
  '.....r..',
  '....rr..',
  '....rpRR',
  '....pRR.',
  '...u....',
  '..u.....',
  '.u......',
  'U.......',
]);
const nemeanLion = [0, 1].map((n) =>
  assemble(
    32, 26,
    [lionTail[n], 25, 1 + n],
    [lionLegs[n], 6, 18],
    [lionBody, 12, 9 + n],
    [lionHead, 1, 1 + n, 'ink2'],
    [lionArrow, 14, n, 'ink'],
  ),
);

const GRIFFIN = {
  W: 'paper3', w: 'paper2', g: 'paper1', G: 'stone3', k: 'ink', y: 'gold3', B: 'gold2', b: 'gold1', c: 'wood2',
  H: 'gold3', F: 'gold2', f: 'gold1', d: 'wood2', e: 'wood1',
  A: 'wood5', a: 'wood4', m: 'wood3', n: 'wood1', N: 'wood1', M: 'wood2', T: 'stone3',
};
const griff = (rows) => dots(rows, GRIFFIN);
const griffinHead = griff([
  '..........w',
  '.........WW..w',
  '....WWWWWw..Wg',
  '...WWWWWWWWWWg',
  '..WWkkkkkWWWwg',
  '.BBWWyykWWWWwg',
  'BBBbWWykWWWWwg',
  'BBbbbWWWWWWwwg',
  'BbccGgWWWWWwg',
  'Bb...WWWWWWwg',
  'b...WWWWWWwwg',
  '...WWWWwWWWwgG',
  '...WgWWWgWWgwg',
  '....W.WgW.WgG',
  '.......W..g',
]);
const griffinBody = griff([
  '...FFFFFFFFFFFFF',
  '..HHHFFFFFFFFHFFF',
  '.HHFFFFFFFFFFFHHFF',
  '.HFFFFFfFFFFFFFHHFf',
  '.FFFFFfffFFFFFFFFFf',
  '.fFFFffffffffFFFFff',
  '..ffffffddddffFFFfd',
  '...dfffd...eddfFFfd',
]);
const griffinLegs = [
  griff([
    '...fFf..Md..eedfFFfd',
    '...BBb..Mn..eed.FFfd',
    '...BBb..Mn...ed.FFfd',
    '...BBb..Mn...ed..FFfd',
    '..BBBb..Mn..eed.FFFfd',
    '.BBbBBbMMMn.eed.FFFFfd',
    '.T.T.T.n.n..ddd.wFwFwd',
  ]),
  griff([
    '..fFFf..Md..eedfFFfd',
    '.BBBb...Mn..ee..FFfd',
    'BBBb....Mn.eed..FFfd',
    'BBb.....Mn.ed....FFfd',
    'BBBBB...Mn.ed....FFfd',
    'T.T.T..MMMneed..FFFFfd',
    '.......n.n.ddd..wFwFwd',
  ]),
];
const griffinTail = [
  griff([
    'FF',
    '.FFf',
    '..FFf',
    '...Ff',
    '...Ff',
    '...Ff',
    '..aMN',
    '.aMMNN',
    '.aMMNN',
    '..MMN',
    '...N',
  ]),
  griff([
    'FF',
    '.FFf',
    '..FFf',
    '...Ff',
    '...Ff',
    '...Ff',
    '...aMN',
    '..aMMN',
    '..aMMN',
    '..MMNN',
    '...NN',
  ]),
];
const griffinWing = [
  griff([
    '.............aaa',
    '..........aaammn',
    '.......aaammmnn.aa',
    '.....aaammmnnaaamn',
    '....aAammnnaammmn',
    '...aAAmmnaammmnn',
    '...aAamnammmnn.aaa',
    '..aAAmAmmnnaaammn',
    '..aAAAamnaammmnn',
    '.aAAmAAammammnn',
    '.aAAAmAAmmmnn.aaa',
    '.aAAAAmAAmnaaammn',
    '.aAAmAAamAammmnn',
    '..aAAmAAmAmmnn',
    '..aaAAmAAAAnn',
    '...aaaAAAmmn',
    '.....mmmnn',
  ]),
  griff([
    '..........aaaaa',
    '.......aaammmmmn',
    '.....aaammmmmnn',
    '....aAmmmnnnnaaaaa',
    '...aAAammnaammmmmn',
    '..aAAmAmmmmmmmnnn',
    '..aAAAmAmnnnnaaa',
    '.aAAmAAmAmnaaammmn',
    '.aAAAmAAamammmmnn',
    '.aAAAAmAAAmmnnn',
    '.aAAmAAAmAmnaaaa',
    '..aAAmAAAAammmn',
    '..aaAAmAAAmnnn',
    '...aaaAAAmmn',
    '.....mmmnn',
  ]),
];
const griffin = [0, 1].map((n) =>
  assemble(
    32, 30,
    [griffinTail[n], 24, 15 + n],
    [griffinLegs[n], 5, 22],
    [griffinBody, 5, 14],
    [griffinWing[n], 13, 1 + n * 3],
    [griffinHead, 1, 2 + n, 'wood2'],
  ),
);

const MANTICORE = {
  L: 'skin3', S: 'skin2', s: 'skin1', z: 'wood2', W: 'paper3', w: 'paper1', g: 'stone3', G: 'stone2', k: 'ink', y: 'gold3',
  m: 'red0', t: 'paper3', H: 'red3', F: 'red2', f: 'red1', d: 'red0', D: 'plum0', q: 'plum3', p: 'plum2', P: 'plum1', o: 'gold2', c: 'paper2',
};
const manticoreDots = (rows) => dots(rows, MANTICORE);
const manticoreHead = manticoreDots([
  '.....f..f.......',
  '..f.fdffdfdf.f..',
  '..fdfddfddfdfd..',
  '.FfdSSSSSSSddfd.',
  'fddSLLLSSSSSddfD',
  '.fSssssssssSsdfD',
  '.dWWSSSSWWWwddfd',
  '.fkySLSkyywSsdd.',
  'fdSSLLSSSSSszdfd',
  '.dwSLLswwwSSzdfD',
  '.fwwwsswwwwwgdfd',
  'fdmmmmmmmmwwgdd.',
  '.wtmtmtmtmwwgdfd',
  '.wmtmtmtmtwggdd.',
  '..wtmtmtmwwgdfd.',
  '..wwwwwwwwggd...',
  '...wgwwwgG......',
  '....wg..........',
]);
const manticoreBody = manticoreDots([
  '...HHHHHFFFFF...',
  '.FFFFFFFFFHHFF..',
  'FFFFFFFFFFFFHHF.',
  'fffffFFFFFFFFFFf',
  'fffffffFFFFFFFFf',
  'ffffffffFFFFFFFf',
  'dffffffddffFFFfd',
  '.ddddddddddffffd',
]);
const manticoreLegs = [
  manticoreDots([
    '.fFFfd..dddddfFFfd',
    '.FFffd..dD.dffFFfd',
    '.FFffd..dD..d.FFfd',
    '.FFffd..dD..dd.FFfd',
    '.FFffd..dD..dd.FFfd',
    '.FFffd..dd..dd.FFfd',
    'HFFffd.ddd.ddFHFFfd',
    'cFcFcd.ddd.ddcFcFcd',
  ]),
  manticoreDots([
    'fFFfd...dddddfFFfd',
    'FFffd...dD.dffFFfd',
    'FFfd...dD....dFFfd',
    'FFfd...dD....d.FFfd',
    'FFfd..ddD...dd.FFfd',
    'FFfd..dd...ddd..FFfd',
    'HFfd..ddd..ddd.FHFfd',
    'cFcd...ddd.ddd.cFcFd',
  ]),
];
const bead = manticoreDots(['.qpp.', 'qpppP', 'ppPPP', '.PPD.']);
const smallBead = manticoreDots(['.qp.', 'qppP', 'pPPP', '.PP.']);
const sting = manticoreDots([
  '...c...c..',
  '....c..c..',
  '.....qpp..',
  '...oqppppP',
  '.yooqpppPP',
  'yy..ppPPPD',
  'y....PPPD.',
]);
/** 마디를 뿌리부터 차례로 얹은 전갈 꼬리. */
const scorpionTail = (big, small) =>
  [...big.map(([x, y]) => [bead, x, y, 'ink']), ...small.map(([x, y]) => [smallBead, x, y, 'ink'])].reduce(place, new Canvas(32, 28));
const manticoreTail = [
  scorpionTail([[24, 14], [26, 11], [26, 7]], [[25, 4], [21, 3]]),
  scorpionTail([[24, 14], [26, 11], [26, 8]], [[25, 5], [21, 4]]),
];
const manticore = [0, 1].map((n) =>
  assemble(
    32, 28,
    [manticoreTail[n], 0, 0],
    [manticoreLegs[n], 6, 19],
    [manticoreBody, 12, 12],
    [manticoreHead, 1, 5 + n, 'plum0'],
    [sting, 12, 1 + n, 'ink'],
  ),
);

const TARASQUE = {
  H: 'wood5', F: 'wood4', f: 'wood3', D: 'wood1', W: 'paper2', w: 'paper1',
  k: 'ink', y: 'gold3', n: 'ink2', r: 'red2', R: 'red0', t: 'paper3',
  L: 'straw3', l: 'straw2', g: 'straw1', G: 'wood1', c: 'paper2', q: 'leaf0', s: 'stone3', S: 'stone2',
};
const tara = (rows) => dots(rows, TARASQUE);
const tarasqueFace = tara([
  '......HHf',
  '.....HFDDf',
  '...HHFFDDF',
  '...HFFFfFf',
  '..HkkkFFf',
  '..FyykFFff',
  '.HHFFfFFf',
  'nnHFFFfFff',
  'nWWWWFfFff',
  'WWkWWWWff',
  'tRtRRtRff',
  '.RRrrRRRf',
  '..RrrrrRf',
  '.tRtRtRW',
  '.WWWWWWw',
  '..wwwww',
]);
/** 얼굴에서 바깥으로 뻗는 갈기. 타래마다 위가 밝고 아래가 어둡다. */
function tarasqueMane() {
  const canvas = new Canvas(19, 19);
  for (let y = 0; y < 19; y++) {
    for (let x = 0; x < 19; x++) {
      const [dx, dy] = [(x - 7) / 10.5, (y - 9) / 8.6];
      const angle = Math.atan2(dy, dx) / (Math.PI * 2) + 1;
      const far = Math.hypot(dx, dy);
      const lock = angle * 15 + far * 0.7;
      const part = lock - Math.floor(lock);
      if (angle < 0.7 || angle > 1.38 || (dy > 0 && x < 7) || far > 0.8 + 0.28 * (1 - Math.abs(part - 0.5) * 2)) continue;
      const light = 0.62 - dy * 0.35 - dx * 0.12 - part * 0.5;
      canvas.set(x, y, tone(['wood1', 'wood2', 'gold1', 'gold1', 'gold2'], light + 0.12));
    }
  }
  return canvas;
}
const tarasqueHead = new Canvas(19, 19).blit(tarasqueMane()).blit(tarasqueFace, 0, 2);
const spikeUp = tara(['..t', '..ts', '.tws', '.tws', '.twsS', 'ttwsS', 'twwsS']);
const spikeLeft = tara(['t', 'tt', '.tws', '.ttws', '..twws', '..ttwsS', '...twsS']);
const spikeRight = tara(['.....t', '...tts', '..ttws', '.ttws', '.twwsS', 'ttwsS', 'twwsS']);
const spikeSide = tara(['..t', '..ts', '.tts', '.twsS', 'ttwsS', '.wsS']);

const PLATE_RAMP = ['leaf0', 'leaf1', 'leaf1', 'leaf2', 'leaf3', 'leaf4'];
const PLATES = [[2, 1], [9, 1], [16, 1], [23, 1], [-1.5, 7], [5.5, 7], [12.5, 7], [19.5, 7], [26.5, 7], [2, 13], [9, 13], [16, 13], [23, 13]];
const plateAt = (x, y) => {
  let [least, nearest] = [Infinity, 0];
  PLATES.forEach(([px, py], i) => {
    const far = Math.hypot(x - px, y - py);
    if (far < least - 0.01) [least, nearest] = [far, i];
  });
  return nearest;
};
/** 거북 등딱지. 육각 판마다 왼쪽 위가 밝고 사이에 골이 있다. */
function tarasqueShell() {
  const canvas = new Canvas(26, 17);
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 26; x++) {
      const [nx, ny] = [(x - 12.5) / 13, (y - 13) / 13.4];
      if (nx * nx + ny * ny > 1) continue;
      const plate = plateAt(x, y);
      if (plateAt(x + 1, y) !== plate || plateAt(x, y + 1) !== plate) canvas.set(x, y, 'leaf0');
      else {
        const lit = plateAt(x - 1, y) !== plate || plateAt(x, y - 1) !== plate;
        canvas.set(x, y, tone(PLATE_RAMP, 0.4 + lambert(nx * 0.9, ny * 0.9 + 0.1) * 0.45 + (lit ? 0.2 : 0)));
      }
    }
  }
  return canvas.map([
    'LLLlqLLLlqLLLlqLLLlqLlllgq',
    '.llgqlllgqlllgqlllgqlllgq.',
    '..qqqqqqqqqqqqqqqqqqqqqq..',
  ], TARASQUE, 0, 14);
}
const nearPaw = tara(['.LLlg', '.Lllg', '.Lllg', 'LLllgg', 'LLllgg', 'cLcLcg']);
const farPaw = tara(['ggG', '.gG', '.gG', '.gG', 'ggG', 'wGw']);
const tarasqueTail = [
  tara([
    '...cc',
    '..cLl',
    '..cLlg',
    '...Llgc',
    '....Llg',
    '...LLgc',
    '...LLlg',
    'LLLLlg',
    'LLllg',
    'lggg',
  ]),
  tara([
    '..cc',
    '.cLl',
    '.cLlg',
    '..LLlg',
    '...LLgc',
    '....Llg',
    '...LLgc',
    'LLLLlg',
    'LLllg',
    'lggg',
  ]),
];
const tarasque = [0, 1].map((n) => {
  const far = [14, 24, 33].map((x, i) => [farPaw, x + (n ? [-1, 1, -1][i] : 0), 23]);
  const near = [7, 17, 27].map((x, i) => [nearPaw, x + (n ? [-1, 1, -1][i] : 0), n && i !== 1 ? 22 : 23]);
  const spikes = [[spikeLeft, 10, 2], [spikeUp, 16, 1], [spikeUp, 22, 1], [spikeRight, 26, 3], [spikeRight, 30, 7]];
  return assemble(
    40, 30,
    [tarasqueTail[n], 32, 11],
    ...far,
    ...near,
    ...spikes.map(([part, x, y]) => [part, x, y + n]),
    [tarasqueShell(), 8, 6 + n],
    ...[18, 25].map((x) => [spikeSide, x + 1, 10 + n, 'leaf0']),
    [tarasqueHead, 1, 7 + n, 'wood0'],
  );
});

export const beasts = { unicorn, cockatrice, nemean_lion: nemeanLion, griffin, manticore, tarasque };
