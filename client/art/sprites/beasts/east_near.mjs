import { Canvas, sprite } from '../../lib/canvas.mjs';

function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

const HOUND = {
  f: 'red1', F: 'red2', H: 'red3', d: 'red0', D: 'plum0', k: 'ink', n: 'ink2', N: 'ink3', e: 'gold3', t: 'paper3',
  o: 'red3', r: 'red2', y: 'gold2', Y: 'gold3', g: 'gold1', m: 'red0',
};
const hound = (rows) => sprite(rows, HOUND);
const houndHead = hound([
  '.....F...f',
  '.....FF.fd',
  '.....Hd.fd',
  '....FFFFff',
  '...FFFkFff',
  '.nFFkkeFff',
  'nnFFFFFfff',
  'FFFFFFffff',
  'FtFtFfffff',
  'YYYYymmffd',
  'gYYyymfffd',
  '.tFtFffdd.',
  '..ffffdd..',
]);
const houndMane = [
  hound([
    '..r.....',
    '..oo..r.',
    '..oyo.or',
    '.oyyooyo',
    'oyYyoyyo',
    'yYYyyyoo',
    'yYYYyyo.',
    'yYYyyoor',
    'YYYyyyo.',
    'yYYyyoo.',
    'yYyyoo..',
    'oyyo....',
  ]),
  hound([
    '.r....r.',
    '.o...oo.',
    '.oo.oyo.',
    'oyyooyyo',
    'oyYooyyr',
    'yYYyyyo.',
    'yYYYyyoo',
    'yYYyyoo.',
    'YYYyyyor',
    'yYYyyoo.',
    'yYyyoo..',
    'oyyo....',
  ]),
];
const houndBody = hound([
  '.....HFFFFf..',
  '..HHFFFFffff.',
  '.HFFFFffffffd',
  '.FFFfffffffdd',
  '.FFffffffdffd',
  '..FFfddd.dffd',
]);
const houndLegs = [
  hound(['..FFdDD...dffd', '..FFdDD....ffd', '..FfdD....Dffd', '..Ffd.D...DDfd', '.NNn.nn..nnNNn']),
  hound(['..FFdDD...dffd', '.FFd..DD...ffd', '.Ffd...D..DDff', 'Ffd...DD.DD.fd', 'NNn..nn..nnNNn']),
];
const houndTail = [
  hound([
    '..r..',
    '..oo.',
    '.oyo.',
    '.oYyr',
    'oyYyo',
    'oYYYo',
    'oyYyo',
    '.oyyo',
    '.oyo.',
    'oyo..',
  ]),
  hound([
    '.r...',
    '.o..r',
    '.oo.o',
    'royoo',
    '.oYyo',
    'oyYyo',
    'oYYYo',
    'oyYyo',
    '.oyo.',
    'oyo..',
  ]),
];
const fireHound = [
  assemble(24, 22, [houndTail[0], 18, 1], [houndLegs[0], 7, 16], [houndBody, 7, 10], [houndMane[0], 8, 1], [houndHead, 1, 3]),
  assemble(24, 22, [houndTail[1], 18, 2], [houndLegs[1], 7, 16], [houndBody, 7, 11], [houndMane[1], 8, 2], [houndHead, 1, 4]),
];

const CROW = {
  k: 'ink2', K: 'ink3', S: 'stone1', p: 'plum1', e: 'gold3', E: 'ink', g: 'gold1', y: 'gold2', Y: 'gold3', s: 'stone2', T: 'stone3',
};
const crow = (rows) => sprite(rows, CROW);
/** 등 뒤에 뜬 해. */
const sun = (() => {
  const disc = new Canvas(16, 16);
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      const far = Math.hypot(x - 7.5, y - 7.5);
      if (far <= 7.8) disc.set(x, y, far > 7 ? 'gold1' : far > 6 ? 'gold2' : 'gold3');
    }
  }
  return disc;
})();
const crowBody = crow([
  '....SKkk...',
  '...SKKkkk..',
  'TTsKeEKkk..',
  '.TsKKKkkk..',
  '....SKkk...',
  '....SKkk...',
  '....SKkkk..',
  '...SKKkkk..',
  '...SKKkkkk.',
  '..SKKkkkkkk',
  '..SKkkkkkkk',
  '...kKkkkkk.',
]);
const crowLegs = [
  crow(['..g...g...g..', '..y...y...y..', '..y...y...y..', 'yyy.yyy.yyy..']),
  crow(['..g...g...g..', '..y...y...y..', '.yy..yy..yy..', '.y...y...y...']),
];
const crowWings = [
  crow([
    's........',
    'Ks.......',
    'KKs......',
    'kKS......',
    'KkKS.....',
    'KKkKS....',
    '.KkKKS...',
    '.kKkKKSS.',
    '..KkKKKKS',
    '..kKkkKKK',
    '...KkKkkK',
    '....K.KkK',
    '......K.K',
  ]),
  crow([
    '......SSS',
    '...sSSKKK',
    '.ssKKKKKK',
    'sKKKKkkKK',
    'KKkkKKkkK',
    'KkKkkK.kK',
    'Kk.Kk....',
    'K........',
  ]),
];
/** 까마귀에 먼저 먹선을 둘러 해와 갈라 놓는다. */
function onSun(...parts) {
  return new Canvas(24, 24).blit(new Canvas(24, 24).blit(sun, 4, 1).outline('ink')).blit(assemble(24, 24, ...parts));
}
const threeLeggedCrow = [
  onSun([crowWings[0], 1, 3], [crowWings[0].flipX(), 14, 3], [crowLegs[0], 6, 15], [crowBody, 6, 4]),
  onSun([crowWings[1], 1, 8], [crowWings[1].flipX(), 14, 8], [crowLegs[1], 6, 15], [crowBody, 6, 4]),
];

const HAETAE = {
  J: 'jade3', j: 'jade2', d: 'jade1', D: 'leaf0', k: 'ink', w: 'paper3', W: 'paper2', s: 'paper1', S: 'stone3', x: 'stone2',
  n: 'blue1', m: 'red0', r: 'red2', t: 'paper3', g: 'gold1', y: 'gold2', Y: 'gold3', c: 'red2', C: 'red1',
};
const haetaeArt = (rows) => sprite(rows, HAETAE);
const curl = haetaeArt(['.wwW.', 'wWWWs', 'wWSWs', 'WWSSs', '.sss.']);
const haetaeFace = haetaeArt([
  '.WWJJJjjWW..',
  '.JWWWJjWWWj.',
  'JwwwJJjwwwjj',
  'JkkwJJjkkwjd',
  'JkkwdjjkkwjD',
  'JJJddddjjjjd',
  'JJJdkdkjjjdd',
  'JtmtmmmtmtjD',
  'jmmmrrrmmmdD',
  '.jjtjjjtjdd.',
  '..jjjjjddd..',
]);
const haetaeHorn = haetaeArt(['....Y', '...Yy', '..Yyg', '..Yyg', '.Yyg.', '.Yyg.', 'YYygg']);
const haetaeBody = haetaeArt([
  '......JJJJJJjj......',
  '...JJJJJJjjjjjjjj...',
  '..JJJJjjjjjjjjjjjjj.',
  '.JJJjdJjjdJjjdJjjjjd',
  '.JJjjjdJjjdJjjdjjjjd',
  '.JJjjjjjdJjjdjjjjjdd',
  '.JjjjjjjjdJjjdJjjjdd',
  '.JjjjjjjjjjjjjJJjjjd',
  '..jjjjddddddddJjjjjd',
]);
const haetaeLegs = [
  haetaeArt(['..JJjjd.ddD..JJjjjd.', '..JJjjd.ddD..Jjjjd..', '..Jjjjd.ddD..Jjjjd..', '.wJjwjj.wdw.wJjwjj..', '.wjwjwj.dwd.wjwjwj..']),
  haetaeArt(['.JJjjd..ddD..JJjjjd.', '.Jjjjd..ddD...Jjjjd.', 'wJjwjj..dddD..Jjjjd.', 'wjwjwj..wdwd.wJjwjj.', '........dwdd.wjwjwj.']),
];
const haetaeTail = [
  haetaeArt([
    '..www..',
    '.wWWWs.',
    'wWSSSWs',
    'wWSWWWs',
    'WWSWsWS',
    '.WWSSsS',
    '..WWsS.',
    '.wWsS..',
    '.WsS...',
    'WsS....',
  ]),
  haetaeArt([
    '...www.',
    '..wWWWs',
    '.wWSSSs',
    '.wWSWWs',
    '.WWSWsS',
    '..WSSsS',
    '..WWsS.',
    '.wWsS..',
    '.WsS...',
    'WsS....',
  ]),
];
const haetaeBell = haetaeArt(['.CcC.', '.yYy.', 'yYyyg', 'yyygg', '.gkg.']);
const haetaePose = (n) =>
  assemble(32, 26,
    [haetaeTail[n], 24, 3], [haetaeLegs[n], 11, 20], [haetaeBody, 11, 11],
    [curl, 14, 4 + n], [curl, 16, 8 + n], [curl, 14, 12 + n], [curl, 10, 2 + n], [curl, 1, 3 + n],
    [haetaeFace, 2, 6 + n], [haetaeHorn, 6, 0 + n], [haetaeBell, 9, 17 + n]);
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
  'tWtmmtWwwwkk.',
  'mmmmmmwwso...',
  'tmtwwwws.....',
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
const gunggiWing = [
  gunggi([
    '...GG..........',
    '..GFFGGG.......',
    '..GFFFFFGGGG...',
    '.GFFFFffffFFGGG',
    '.GFFFfKKKKKKKK.',
    '.GFFFFFffffFFG.',
    '.GFFfFfKKKKKK..',
    '.GFFfFFFfffFG..',
    'GFFfFFfKKKKK...',
    'GFFfFFFfffG....',
    'GFFfFfKKKK.....',
    'FFfFFFffG......',
    '.FfFFff........',
  ]),
  gunggi([
    '..GGGGG........',
    '.GFFFFFGGGG....',
    '.GFFFFFFFFFGGG.',
    'GFFFfFFFffffFFG',
    'GFFfFFFfKKKKKK.',
    'GFFfFFfFfffffFG',
    'FFfFFfFFKKKKKK.',
    '.FfFFFfKfffFG..',
    '..fFFfKFKKKK...',
    '...ffKFFfG.....',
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
const outlined = (part) => new Canvas(part.width + 2, part.height + 2).blit(part, 1, 1).outline('ink');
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
