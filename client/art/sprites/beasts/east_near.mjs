import { Canvas, sprite } from '../../lib/canvas.mjs';

function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

/** 조각 하나에 먹선을 두른다. */
const outlined = (part) => new Canvas(part.width + 2, part.height + 2).blit(part, 1, 1).outline('ink');

const HOUND = {
  f: 'red1', F: 'red2', H: 'red3', d: 'red0', D: 'plum0', k: 'ink', n: 'ink2', N: 'ink3', t: 'paper3',
  o: 'red3', r: 'red2', y: 'gold2', Y: 'gold3', m: 'red0',
};
const hound = (rows) => sprite(rows, HOUND);
const houndHead = hound([
  '.....F.f.',
  '....HF.ff',
  '....FmFfm',
  '....HFFFf',
  '...HkkFFf',
  '.HHFFYYFf',
  'nHFFFFFFf',
  '.YtYtYfFf',
  '..HHFFffd',
  '....ffdd.',
]);
const houndMane = [
  hound([
    '...r...',
    '..oo...',
    '.oyo...',
    'oyyo.r.',
    'yYyooo.',
    'yYYyo..',
    'yYYyo.r',
    'yYYyyoo',
    '.yyyyo.',
    '..ooo..',
  ]),
  hound([
    '..r....',
    '..oo...',
    '.oyo.r.',
    'oyyo.o.',
    'yYyooo.',
    'yYYyo..',
    'yYYyo..',
    'yYYyyor',
    '.yyyyo.',
    '..ooo..',
  ]),
];
const houndBody = hound([
  '..HFFf.........',
  '.HFFFFFFffffo..',
  'HFFFfffffffff..',
  'HFFFffffffffffd',
  'FFFfffffffffffd',
  '.FFfdd...Fffffd',
]);
const houndLegs = [
  hound(['.HFfd....Ffffd.', '.HFfD....Dffd..', '..FfD....D.ffd.', '..FfD....D.ffd.', '.NNNn...nnNNn..']),
  hound(['.HFfd....Ffffd.', '.HFdD....Dffd..', 'HFf.D....D.ffd.', 'FFd.DD...D.ffd.', 'NNn..nn.nnNNn..']),
];
const houndTail = [
  hound(['.r...', '.oo..', '..oo.', '..oyr', '..oyo', '.oyyo', '.oYyo', 'oyYyo', '.oYyo', 'oyyo.', 'oyo..']),
  hound(['..r..', '..oo.', '.oo..', '.oyo.', '.oyyo', 'royyo', 'oyYyo', '.oYyo', '.oYyo', 'oyyo.', 'oyo..']),
];
const fireHound = [0, 1].map((n) =>
  assemble(24, 22,
    [houndTail[n], 18, 1 + n], [houndLegs[n], 5, 16], [houndBody, 5, 10 + n],
    [houndMane[n], 10, 4 + n], [houndHead, 1, 2 + n]));

const CROW = {
  k: 'ink2', K: 'ink3', S: 'stone1', s: 'stone2', e: 'gold3', E: 'ink', r: 'red2', g: 'gold1', y: 'gold2',
  T: 'paper1', t: 'stone3',
};
const crow = (rows) => sprite(rows, CROW);
/** 등 뒤에 뜬 꽉 찬 해. */
const sun = (() => {
  const disc = new Canvas(18, 18);
  for (let y = 0; y < 18; y++) {
    for (let x = 0; x < 18; x++) {
      const far = Math.hypot(x - 8.5, y - 8.5);
      if (far <= 7.9) disc.set(x, y, far > 6.9 ? 'gold1' : Math.hypot(x - 6.5, y - 6) < 4.2 ? 'gold3' : 'gold2');
    }
  }
  return disc.outline('ink');
})();
const crowBody = crow([
  '......r.',
  '...SKkk.',
  '..SKKk..',
  'TTKeEk..',
  '.ttKkk..',
  '...SKk..',
  '..SKKkk.',
  '..SKkkk.',
  '..SKKkk.',
  '..SKkkk.',
  '..KKkkk.',
  '...kkk..',
]);
const crowLegs = [
  crow([
    '...g...g...g...',
    '..y....y....y..',
    '..y....y....y..',
    '.yyy...y...yyy.',
    '......yyy......',
  ]),
  crow([
    '...g...g...g...',
    '...y...y...y...',
    '..y....y....y..',
    '.yy....y....yy.',
    '......yy.......',
  ]),
];
const crowWings = [
  crow([
    '..s.........',
    '..Ks........',
    's.KKs.......',
    'Ks.KKs......',
    'KKsKKKs.....',
    '.KKkKKKs....',
    's.KKkKKKs...',
    'KKsKKkKKKsss',
    '.KKKkKKkKKKK',
    '...KKkKKkKKK',
    '.....kKKkKKk',
    '........kkkk',
  ]),
  crow([
    'ss..........',
    'KKssssss....',
    'kKKKKKKKssss',
    '.KkKKKKKKKKK',
    '..k.KKkKKkKK',
    '.....k.KkKKk',
    '........KkKk',
    '..........kk',
  ]),
];
/** 까마귀에 먼저 먹선을 둘러 해와 갈라 놓는다. */
const onSun = (...parts) => new Canvas(28, 24).blit(sun, 5, 0).blit(assemble(28, 24, ...parts));
const threeLeggedCrow = [
  onSun([crowWings[0], 1, 3], [crowWings[0].flipX(), 15, 3], [crowLegs[0], 6, 15], [crowBody, 10, 4]),
  onSun([crowWings[1], 1, 8], [crowWings[1].flipX(), 15, 8], [crowLegs[1], 6, 15], [crowBody, 10, 4]),
];

const HAETAE = {
  J: 'jade3', j: 'jade2', d: 'jade1', D: 'leaf0', k: 'ink', w: 'paper3', W: 'paper2', s: 'paper1', S: 'stone3',
  m: 'red0', r: 'red2', g: 'gold1', y: 'gold2', Y: 'gold3', c: 'red2', C: 'red1',
};
const haetaeArt = (rows) => sprite(rows, HAETAE);
const curl = haetaeArt(['.www.', 'wWWWs', 'wWWWs', 'WWWsS', '.sSS.']);
const bigCurl = haetaeArt(['..www..', '.wWWWs.', 'wWSSSWs', 'wWSwWWS', 'WWSWsWS', '.WWSSsS', '..sSSS.']);
const haetaeFace = haetaeArt([
  '...JJJJjj...',
  '..JJJJJjjjyy',
  'yyJJJJjyyyyd',
  '.yyyJJyykkkd',
  '.kkkJjkwkwwj',
  '.wkwJjdwkwwj',
  '.wkwJJjdwwdj',
  '.JJJJJJjddjj',
  'JkJJJkJjjjjd',
  'kkkkkkkkkjjd',
  '.wmmmmmwmkdd',
  '.wmrrrmwmkd.',
  '..krrrrkkdd.',
  '..JJjjjddd..',
]);
/** 얼굴을 두른 소용돌이 갈기. [조각, x, y]를 뒤에서 앞 순서로. */
const haetaeMane = [
  [curl, 2, 2], [curl, 6, 2], [bigCurl, 11, 5], [bigCurl, 12, 10],
  [bigCurl, 8, 14], [curl, 5, 15], [curl, 1, 14],
];
const haetaeHorn = haetaeArt(['.......YYY', '....YYYyg.', '..YYyyg...', '.YYyg.....', 'YYyg......', 'Yyg.......']);
const haetaeBody = haetaeArt([
  '......JJJJJJjj......',
  '...JJJJJJjjjjjjjj...',
  '..JJJJjjjjjjjjjjjjj.',
  '.JJJjjjjjjjjjjjjjjjd',
  '.JJjjjjjjjjjjjjjjjdd',
  '.JJjjjjjjjjjjjjjjjdd',
  '.JjjjjjjjjjjjjjjjJjd',
  '.JjjjjjjjjjjjjJJjjdd',
  '..jjjjddddddddJJjjjd',
]);
const scale = haetaeArt(['J...d', 'dj.dd', '.ddd.']);
const haetaeLegs = [
  haetaeArt(['.JJjjdDD....JJjjjd..', '.JJjjdDD....JJjjjdWs', '.JjjjdDD.....JjjjdS.', 'wJjwjjwdD...wJjwjj..', 'wjwjwjdwd...wjwjwj..']),
  haetaeArt(['.JJjjdDDD...JJjjjd..', 'JJjjd..DD...JJjjjdWs', 'Jjjjd..DDD...JjjjdS.', 'Jjwjj..wdD..wJjwjj..', 'wjwjw..dwd..wjwjwj..']),
];
const haetaeTail = [
  haetaeArt(['..www..', '.wWWWs.', 'wWSSSWs', 'wWSWWWs', 'WWSWsWS', '.WWSSsS', '..WWsS.', '.wWsS..', '.WsS...', 'WsS....']),
  haetaeArt(['...www.', '..wWWWs', '.wWSSSs', '.wWSWWs', '.WWSWsS', '..WSSsS', '..WWsS.', '.wWsS..', '.WsS...', 'WsS....']),
];
const haetaeBell = haetaeArt(['.CcC.', '.yYy.', 'yYyyg', 'yyygg', '.gkg.']);
const haetaePose = (n) =>
  assemble(32, 26,
    [haetaeTail[n], 23, 3], [haetaeLegs[n], 7, 20], [haetaeBody, 7, 11],
    [scale, 19, 12], [scale, 22, 14], [scale, 19, 16],
    ...haetaeMane.map(([part, x, y]) => [part, x, y + 1 + n]),
    // 뿔은 갈기 앞에서만 먹선을 두르고 이마에서는 살에서 바로 돋는다.
    [outlined(haetaeHorn), 5, n], [haetaeFace, 1, 5 + n], [haetaeHorn, 6, 1 + n], [haetaeBell, 8, 19 + n]);
const haetae = [haetaePose(0), haetaePose(1)];

const GUNGGI = {
  o: 'gold1', O: 'gold2', d: 'wood2', D: 'wood1', k: 'ink2', K: 'ink3', e: 'ink', y: 'gold3', w: 'paper2', W: 'paper3', s: 'paper1',
  n: 'red1', m: 'red0', t: 'paper3', r: 'rose', f: 'stone1', F: 'stone2', G: 'stone3',
};
const gunggi = (rows) => sprite(rows, GUNGGI);
const gunggiHead = gunggi([
  '....OO..oo...',
  '...OrO.Oro...',
  '...OOkOOko...',
  '..OOOkOOkoo..',
  '.OOOkkOOookk.',
  '.OkkyyOOoooo.',
  'OOOyeWOOokkk.',
  'nnOOOOOooooo.',
  'nnOOOowwwwkk.',
  'OWWwwwWwwwo..',
  'mWmmmWwwwwkk.',
  'mtnnntmwso...',
  '.mtmtmwws....',
  '.wwwsss......',
]);
const gunggiBody = gunggi([
  '....OOOOOOOoooo....',
  '..OOOkOOOkoookooo..',
  '.OOOkkOOkkookkooko.',
  '.OOOkOOOkoookookko.',
  '.OOokoookkookookood',
  '.Oookkoookoookkookd',
  '..wwookoookoookoodd',
  '...wwwwwwsssdoookod',
]);
const gunggiLegs = [
  gunggi(['..OOood..ddd..OOood.', '..Okkod..kkd..Okkkd.', '..OOood..ddd...OOod.', '..Okkod..kkd...Okkd.', '..OOood..ddd...OOod.', '.wwwWsd.sss..wwwWs..']),
  gunggi(['..OOood..ddd..OOood.', '.Okkod...dkkd.Okkkd.', '.OOood....ddd..OOood', 'Okkod.....kkd...Okkd', 'OOood....ddd....OOod', 'wWsd....sss...wwwWs.']),
];
// 깃 넷이 뒤로 갈라진 날개.
const gunggiWing = [
  gunggi([
    '....GG.........',
    '...GFFGGG......',
    '..GFFFFFFGGG...',
    '..GFFFFFFFFFGGG',
    '..GFFFFFfffffK.',
    '.GFFFfFFKKKK...',
    '.GFFfFFFFFFFGG.',
    '.GFFFFFFffffK..',
    '.GFFFfFKKKK....',
    'GFFFfFFFFFGG...',
    'GFFfFFFfffK....',
    'FFFFFfKKK......',
    '.FFfFFFGG......',
    '..fFfffK.......',
  ]),
  gunggi([
    '...GGGG........',
    '..GFFFFGGGG....',
    '.GFFFFFFFFFGGG.',
    '.GFFFFFFFffffGG',
    '.GFFFfFFFKKKK..',
    'GFFFfFFFFFFFGG.',
    'GFFFFFFFffffK..',
    'FFFfFFfKKKK....',
    'FFfFFFFFFGG....',
    '.fFFFfffK......',
    '..ffFKKK.......',
    '...fFFGG.......',
    '....ffK........',
  ]),
];
const gunggiSpikes = gunggi([
  '...s...s..',
  's..Ds..Ds.',
  'Ds.DD.sDD.',
  '.DsdDsDdDs',
  's.DDdDDdDD',
  'DsDdDDdDDd',
  '.DdDDdDDd.',
  '..DdDdDd..',
]);
const gunggiTail = gunggi(['oo.', '.Oo', '.kk', '.Oo', '.Oo', '.kk', '.Oo', 'kkk', 'kk.']);
const gunggiPose = (n) =>
  assemble(32, 26,
    [outlined(gunggiTail), 27, 12], [gunggiLegs[n], 9, 19], [gunggiBody, 9, 12 + n],
    [gunggiSpikes, 8, 5 + n], [gunggiWing[n], 16, n ? 4 : 1], [gunggiHead, 1, 7 + n]);
const wingedTiger = [gunggiPose(0), gunggiPose(1)];

export const beasts = {
  fire_hound: fireHound,
  three_legged_crow: threeLeggedCrow,
  haetae,
  winged_tiger: wingedTiger,
};
