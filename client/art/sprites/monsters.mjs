import { Canvas, sprite } from '../lib/canvas.mjs';

function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

const INK_DROP = { b: 'blue0', d: 'ink2', B: 'blue1', C: 'blue2', W: 'blue4', p: 'paper3', e: 'ink', o: 'red1' };
const inkDrop = [
  sprite(
    [
      '................',
      '........B.......',
      '.......Bb.......',
      '.......Bb.......',
      '......CBbb......',
      '.....CBBbbb.....',
      '....CWCBbbbd....',
      '...CWCBBbbbdd...',
      '...CCBBbbbbbd...',
      '..BBppBbbppbdd..',
      '..BBpeBbbpebdd..',
      '..Bbpebbbpebdd..',
      '..BbbbboobbbdB..',
      '...bbbbbbbbBB...',
      '....dddddddd....',
      '................',
    ],
    INK_DROP,
  ).outline('ink'),
  sprite(
    [
      '................',
      '................',
      '................',
      '.........B......',
      '.......BBb......',
      '......CBbb......',
      '....CCWBbbbd....',
      '...CWWCBbbbbd...',
      '..CWCCBBbbbbdd..',
      '.CBBppBbbppbbdd.',
      '.BBBpeBbbpebbdd.',
      '.BBbpebbbpebbdd.',
      '.BbbbbboobbbbdB.',
      '..bbbbbbbbbbBB..',
      '...dddddddddd...',
      '................',
    ],
    INK_DROP,
  ).outline('ink'),
];

const ACORN = {
  c: 'wood2', C: 'wood3', d: 'wood1', a: 'wood4', A: 'wood5', b: 'wood3', t: 'wood2',
  k: 'wood1', g: 'leaf4', G: 'leaf5', e: 'ink', p: 'rose',
};
const acorn = (rows) => sprite(rows, ACORN);
const acornBody = acorn([
  '..........gGG...',
  '.......k.gGg....',
  '.......kgg......',
  '....CCCkcccc....',
  '...CCcCccdccd...',
  '..CCcCccdccdcd..',
  '..CcCccdccdcdd..',
  '.CcCccdccdcdcdd.',
  '.dddddddddddddd.',
  '..aAAAaaaaabbb..',
  '..aAAeaaaeabbb..',
  '..aAAeaaaeabbb..',
  '..aApaaaaapabb..',
  '...aaaaeeaabb...',
  '....aaaaabbb....',
  '......aabb......',
]);
const acornSprite = [
  assemble(16, 18, [acorn(['t..............t', '.t............t.']), 0, 12], [acorn(['.t...t.', 'tt...tt']), 5, 15], [acornBody, 0, 0]),
  assemble(16, 18, [acorn(['.t............t.', 't..............t']), 0, 11], [acorn(['.t..t..', 'tt..tt.']), 5, 15], [acornBody, 0, 1]),
];

const TOAD = {
  g: 'straw1', G: 'straw2', h: 'straw3', l: 'paper1', L: 'paper2', m: 'red0', y: 'gold2', k: 'ink', w: 'paper3',
  s: 'wood1', c: 'wood2', C: 'wood4', d: 'wood0',
};
const toad = (rows) => sprite(rows, TOAD);
const toadBody = toad([
  '...........sCs.......',
  '..........sCcsCs.....',
  '...yy....sCcsCcsCs...',
  '..ywky.hsCcsCcsCcss..',
  '.hykkyhGsscsCcsCcsCs.',
  '.hGyyGGGgsCcssCcssCcs',
  'hGGGGGGGgsscsCcsCcsss',
  'hGGgGGGGGggsssCcsCcsd',
  'mmmmmmmmmgggggsscsssd',
  '.LLLLLLLgggggggggssd.',
  '.lLLLLLlggGGgggggggd.',
  '..llLLlggGGggggGGggg.',
]);
const pineconeToad = [
  assemble(
    24, 18,
    [toad(['.hGg.......hGgg.hGgd..', 'hGg........hGgd..hGgd.', 'yyy.......yyyd..yyyyd.']), 1, 14],
    [toadBody, 1, 3],
  ),
  assemble(
    24, 18,
    [toad(['.hGg.......hGgg.hGgd..', 'hGg........hGgd..hGgd.', 'yyy.......yyyd..yyyyd.']), 1, 14],
    [toad(['LLLLLL', '.lLLl.']), 1, 14],
    [toadBody, 1, 4],
  ),
];

const GOBLIN = {
  h: 'ink2', H: 'ink3', p: 'plum2', P: 'plum3', q: 'plum1', y: 'gold3', e: 'ink', m: 'red0', t: 'paper3',
  n: 'paper2', N: 'paper1', M: 'stone3', s: 'straw3', S: 'straw1', r: 'straw2', u: 'wood2', U: 'wood1',
  k: 'ink2', g: 'gold2', G: 'gold3', W: 'paper3', o: 'gold1', R: 'red2',
};
const goblin = (rows) => sprite(rows, GOBLIN);
const goblinBody = goblin([
  '.........nN.........',
  '........nNM.........',
  '....hh.HnNMhh.hh....',
  '...hHHhHnNMhhhhh....',
  '.hhHHhhhhhhhhhhhhh..',
  '..hHhPPPPppppqhhhh..',
  '.hHhPPPppppppqqhhhh.',
  '..hPhhhppphhhpqhhh..',
  '..hPyyyhphyyypqqh...',
  '.PPPyeyppPyeypqqqq..',
  '..PPPppPPqppppqqq...',
  '...PtmmmmmmtmpqH....',
  '...PPmmtmmmmpqq.....',
  '....PPppppppqq......',
]);
const goblinTorso = goblin([
  '...PPPPpppppqqqq....',
  '..PPpPPppppppqqpqq..',
  '..PpqPpPpppqpqqqpq..',
  '..PpqPPppppppqq.pq..',
  '..PP.SsrsSrsSrr.pq..',
  '.....srsSrsSrsS.PP..',
  '.....sSrsSrsSr......',
]);
const goblinLegs = [
  goblin(['.....PPq..Ppq.......', '.....PPq..PPqq......', '....PPpq..PPppq.....']),
  goblin(['.....PPq...Ppq......', '....PPq....PPqq.....', '...PPpq....PPppq....']),
];
const lantern = goblin(['..U...', '.kkkk.', 'gGGgoo', 'GWGggo', 'GWGggo', 'gGGgoo', '.kkkk.', '..RR..', '..R...']);
const pole = goblin(['.uuuU...', 'u...uuU.', 'U.....uU']);
const lanternGoblin = [
  assemble(24, 24, [goblinLegs[0], 4, 20], [goblinTorso, 4, 14], [goblinBody, 4, 1], [pole, 2, 12], [lantern, 1, 14]),
  assemble(24, 24, [goblinLegs[1], 4, 20], [goblinTorso, 4, 15], [goblinBody, 4, 2], [pole, 2, 13], [lantern, 1, 15]),
];

const WOLF = {
  f: 'stone1', F: 'stone2', D: 'ink3', d: 'ink2', w: 'stone3', y: 'gold3', k: 'ink', n: 'ink', t: 'paper3', m: 'red1',
  s: 'straw1', r: 'straw3', R: 'paper2',
};
const wolf = (rows) => sprite(rows, WOLF);
const wolfBody = wolf([
  '....f...f.............',
  '....Ff..Ff............',
  '....Fmf.Fmf...........',
  '....FffFfffD..........',
  '...FFfffffffD.........',
  '.FFFFyyffffffD........',
  'nFFFFfykffffffD.......',
  'nfffffffffDffffDf.....',
  '.tftfffffDDfffffffff..',
  '.mmmtmffDDFfffffffffD.',
  '..twwwwDDFFfffffffffD.',
  '....DDDDwFFfffffffffDD',
  '......DDwwFfffffffffDD',
  '.......DwwwfDDDDDfffDD',
]);

/** 뒤로 쓸려 넘어간 갈대 갈기. */
const mane = wolf([
  '.......R....R...',
  '....R..rR..rR...',
  '...rR.srR.srR.R.',
  '..srRsrR.srR.rR.',
  '.srRsrRsrRssrRs.',
  'srRsrRsrRssrRsR.',
  'srrsrrsrrsrrsrR.',
  '.sssrsssrsssrr..',
  '...s...s...s....',
]);
const wolfLegs = [
  wolf(['.......FfwD..dd.DFfffD', '.......FfD...dd..DfFfD', '.......FfD..dd....FfDd', '......FFfD.ddd...FFfDd', '......FFF..ddd...FFF..']),
  wolf(['......FfwD...dd.DFfffD', '.....FfD.....dd.DfFfDd', '....FfD.....dd..FfD.dd', '...FFf......dd.FfD..dd', '...FF......ddd.FFF.ddd']),
];
const reedWolf = [
  assemble(24, 22, [wolfLegs[0], 1, 16], [wolfBody, 1, 2], [mane, 8, 2]),
  assemble(24, 22, [wolfLegs[1], 1, 16], [wolfBody, 1, 3], [mane, 8, 3]),
];

const CAIRN = {
  H: 'paper1', h: 'stone3', m: 'stone2', d: 'stone1', D: 'ink3', k: 'ink',
  g: 'leaf2', G: 'leaf4', j: 'jade2', J: 'jade3', w: 'paper3', r: 'red2',
};
const cairn = (rows) => sprite(rows, CAIRN);
const cairnTop = cairn([
  '..........Hh..........',
  '.........HhmD.........',
  '.......Hhhhhmmd.......',
  '......Hhhhmmmmmdd.....',
  '.......kkkkkkkkk......',
  '.......hmmmmdmdD......',
]);
const cairnBody = cairn([
  '....Hhhhhmmmmmmmddd...',
  '...GHhhhmmmmmmmmmddd..',
  '...gkkkkkkkkkkkkkkk...',
  '.....hkkkmwwmkkkdD....',
  '.....hkJJkwrkJJkdD....',
  '.....hkJjkwwkJjkdD....',
  '.....hmkkmwrmkkmdD....',
  '.....hmmmmmmmmmmdD....',
  '....HhhhhmmmmmmmddG...',
  '...HhhhmmmmmmdmmmgGd..',
  '....kkkkkkkkkkkkkkk...',
  '.....hmmmdmmmmmmdD....',
  '.....hmmmdDmmgGmdD....',
  '...Hhhhhmmmmmmggmddd..',
  '...hmmmmmmdmmmmmmddd..',
  '...dddddddddddddddDD..',
]);
const cairnFists = [cairn(['Hhm', 'hmd', 'mmd', '.Dd', '...', '...']), cairn(['.hm', 'Hhm', 'hmd', 'mmd', 'dDD', '...'])];
const stoneCairn = [
  assemble(24, 24, [cairnTop, 1, 1], [cairnBody, 1, 7], [cairnFists[0].flipX(), 1, 14], [cairnFists[0], 20, 14]),
  assemble(24, 24, [cairnTop, 0, 1], [cairnBody, 1, 7], [cairnFists[1].flipX(), 1, 11], [cairnFists[1], 20, 15]),
];

const FOX = {
  a: 'blue5', A: 'paper3', b: 'blue4', c: 'blue3', C: 'blue2', w: 'paper3', k: 'ink', r: 'red2', R: 'red1', p: 'plum2',
};
const fox = (rows) => sprite(rows, FOX);
const foxTails = [
  fox([
    '..A....A....',
    '.Aa...Aab...',
    '.Aab..aab.A.',
    '.aabc.abbcAa',
    '.aabbcabbcab',
    '.Aabbcabbcab',
    '..aabbcabcab',
    '..aabbcabcbc',
    '...aabbabcbc',
    '...aabbabbc.',
    '....aabbbcc.',
    '....aabbbc..',
    '...aabbbcc..',
  ]),
  fox([
    '...A....A...',
    '..Aab..Aab..',
    'A.aab..abbA.',
    'Aaaabcabbcaa',
    'aabaabbabcab',
    '.aabaabbabcb',
    '.aabbaabbacb',
    '..aabbaabbcc',
    '...aabbabbc.',
    '...aabbabbc.',
    '....aabbbcc.',
    '....aabbbc..',
    '...aabbbcc..',
  ]),
];
const foxBody = fox([
  '.A....A...............',
  '.Aa..Aa...............',
  '.Apa.Apb..............',
  '.AaaAaab..............',
  '.AAaaaabb.............',
  'AArraaarrb............',
  'AAarrarrab............',
  '.AAaaaaabbC...........',
  '..AAaaabbbC...........',
  '..AkkAabbCAAA.........',
  '...AAAabAAAaaaaab.....',
  '....wwwwAAaaaaaabbC...',
  '....wwwwwAaaaaaaabC...',
  '.....wwwwaaaaaaabbC...',
  '......wwwaaaaabbbbC...',
]);
const foxLegs = [
  fox(['......aabaCCCCCabbC...', '......aab.CC..CabbC...', '......ab.C.C..C.abC...', '......ab.CC..CC.abC...', '.....AAb.CC..CC.AAb...']),
  fox(['......aabaCCCCCabbC...', '.....aab..CC..CabbCC..', '....aab..CC...aab.CC..', '...aab...CC..aab..CC..', '...AAb..CCC..AAb.CCC..']),
];
const frostFox = [
  assemble(24, 24, [foxTails[0], 11, 1], [foxLegs[0], 1, 18], [foxBody, 1, 3]),
  assemble(24, 24, [foxTails[1], 11, 2], [foxLegs[1], 1, 18], [foxBody, 1, 4]),
];

const WARRIOR = {
  k: 'ink2', K: 'ink3', H: 'stone1', h: 'stone2', z: 'ink', y: 'gold3', Y: 'gold2', c: 'blue1', C: 'blue2', i: 'blue3',
  b: 'blue0', B: 'plum1', r: 'red1', R: 'red2', m: 'blue4', M: 'paper3', n: 'blue3', u: 'wood1', U: 'wood2', g: 'gold1', G: 'gold2',
};
const warrior = (rows) => sprite(rows, WARRIOR);
const warriorBody = warrior([
  '........RRr.........',
  '........GGr.........',
  '.......HHKKkk.......',
  '......HhHKKKkk......',
  '.....HhHKKKKKkk.....',
  '....gGGGGGGGGGgg....',
  '...HKzzzzzzzzzzkk...',
  '...HKyyzzzzyyzzkk...',
  '...HKzyyzzyyzzzkk...',
  '...HKkzzzzzzzzkkk...',
  '..HHHkcCcccCcckHKk..',
  '.HhHKKkkcccckkHKKKk.',
  '.HHKKKkGKKKKgkKKKkk.',
  '.gGGGgkKGKKgKkgGGgg.',
  '..HKk.KKKGgKKk.HKk..',
  '..HKk.rRRRRrrr.HKk..',
  '..CCc.HKKkKKkk.Ccc..',
]);
const warriorFeet = [
  warrior(['.....HKKKkKKKkk.....', '.....gGGgkgGGgg.....', '....cCiCcccCiCcc....', '..cCicCccCcccicCcc..', '...cc.ccCc..ccc.cc..']),
  warrior(['.....HKKKkKKKkk.....', '.....gGGgkgGGgg.....', '...cCiCcccCiCccc....', '..ccccCcCiccCccicc..', '.cc.cCcc..ccCc.cc...']),
];
const glaive = warrior([
  '.Mmn..',
  '.Mmn..',
  'Mmmn..',
  'Mmmn..',
  'Mmn...',
  '.mnn..',
  '.gGg..',
  '..R...',
  '.RUu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
  '..Uu..',
]);
const stormWarrior = [
  assemble(24, 24, [warriorFeet[0], 4, 18], [warriorBody, 4, 1], [glaive, 1, 3]),
  assemble(24, 24, [warriorFeet[1], 4, 18], [warriorBody, 4, 2], [glaive, 1, 2]),
];

const TIGER = {
  f: 'ink2', F: 'ink3', h: 'stone1', d: 'ink', o: 'red2', O: 'gold1', y: 'gold3', e: 'red1', w: 'stone2', W: 'stone3', t: 'paper3', m: 'red1', n: 'ink',
};
const tiger = (rows) => sprite(rows, TIGER);
const tigerBody = tiger([
  '.F......F.............',
  '.Fm.hh.mF.........Ff..',
  '.hFFooFFf........hofo.',
  'hFFFFFFFFf.hhhh...FF.f',
  'hFoFooFoFfhFoFFohh.oF.',
  'hooFFFFoofFooFFoFFofff',
  'hyyoFFoyyfFoFFooFFoFf.',
  'hFyyFFyyFfooFFoFFooFff',
  'oFFFWWFFFfoFFooFFoFFof',
  '.WWWnnWWWfFFFoFFooFFof',
  '.WmtmmtmWfFFFoFFoFFoof',
  '.WmmmmmmWffFFFFFoFFoff',
  '..WtWWtWffFFFFFFFFFFff',
  '...WWWWffFFFFfffffFFFf',
]);
const tigerLegs = [
  tiger(['...hFFofffddddddhFFoff', '...hFFff.....fffhFFFof', '..hFFof......fofhFFFff', '..hFFFf......fff.hFFff', '..WWWWf......www.WWWWw']),
  tiger(['...hFFofffddddddhFFoff', '..hFFff.....fffhFFFoff', '.hFFof.....fof.hFFf.ff', '.hFFf......fff.hFFf.ff', '.WWWW.....wwww.WWWWwww']),
];
const ebonyTiger = [
  assemble(24, 22, [tigerLegs[0], 1, 16], [tigerBody, 1, 2]),
  assemble(24, 22, [tigerLegs[1], 1, 16], [tigerBody, 1, 3]),
];

export const monsters = {
  ink_drop: inkDrop,
  acorn_sprite: acornSprite,
  pinecone_toad: pineconeToad,
  lantern_goblin: lanternGoblin,
  reed_wolf: reedWolf,
  stone_cairn: stoneCairn,
  frost_fox: frostFox,
  storm_warrior: stormWarrior,
  ebony_tiger: ebonyTiger,
};
