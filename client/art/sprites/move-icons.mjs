import { Canvas } from '../lib/canvas.mjs';
import { INNER, PLATES, draw, empty, layered, plate, solid } from './weapon-skills.mjs';

/**
 * 이동 스킬 아이콘 9개. 무기의 바탕색 위에 발과 자취를 그려, 때리는 스킬과 달리 자리를 옮기는 것임이 읽히게 한다.
 * 가는 쪽은 오른쪽이고, 물러서는 활만 왼쪽으로 뛴다.
 */
const BOOT = solid([
  '..........',
  '..KKK.....',
  '..KhhH....',
  '..KhhH....',
  '..KhhHH...',
  '..KhhhhHH.',
  '..KhhhhhH.',
  '..kkkkkkk.',
  '..........',
]);
const FIGURE = ['.aa.', '.aa.', 'aaaa', 'aaaa', '.aa.', '.aa.', 'a..a', 'a..a'];
/** 잔상 하나. 뒤에 남은 것일수록 어두운 색으로 찍는다. */
const figure = (ink) => draw(FIGURE.map((row) => row.replaceAll('a', ink)));
const CHEVRON = draw(['yy..', '.yy.', '..yy', '.yy.', 'yy..']);
const PRINT = solid(['......', '..xx..', '.xxxx.', '.xxxx.', '..xx..', '......', '..xx..', '..xx..', '......']);

/** 도는 길. 각도는 도 단위이고 오른쪽이 0, 아래가 90이다. from에서 to까지 시계 방향으로 긋는다. */
function loop(cx, cy, radius, from, to) {
  const canvas = empty();
  for (let y = 0; y < INNER; y++) {
    for (let x = 0; x < INNER; x++) {
      const turn = ((((Math.atan2(y - cy, x - cx) * 180) / Math.PI - from) % 360) + 360) % 360;
      if (turn <= to - from && Math.abs(Math.hypot(x - cx, y - cy) - radius) <= 0.8) canvas.set(x, y, 'paper3');
    }
  }
  return canvas;
}

const drawings = {
  glaive: layered(
    [draw(['xxxxxx', '......', '..xxxx', '......', 'xxxxx.', '......', '.wwww.']), 0, 3],
    [BOOT, 4, 3],
    [draw(['y.', '.y', 'y.']), 12, 1],
  ),
  katana: layered(
    [figure('N'), 0, 3],
    [figure('m'), 4, 3],
    [solid(['......', ...FIGURE.map((row) => `.${row.replaceAll('a', 'x')}.`), '......']), 8, 2],
    [draw(['nnnnnnnn', '........', 'mmmmmmmm']), 0, 12],
  ),
  twin: layered(
    [layered([loop(6.5, 6.5, 4.6, 205, 505)], [draw(['..x..', '.xxx.', 'xxxxx']), 0, 6]).outline('ink')],
    [solid(['....', '.rr.', '.rd.', '....']), 5, 5],
  ),
  great: layered(
    [CHEVRON, 0, 4],
    [CHEVRON, 3, 4],
    [solid([
      '........',
      '.ywwwwy.',
      '.wmmmmn.',
      '.wmyymn.',
      '.wmyymn.',
      '.wmmmmn.',
      '.wmmmmn.',
      '..wmmn..',
      '...nn...',
      '........',
    ]), 6, 2],
  ),
  guard: layered(
    [PRINT, 1, 5],
    [PRINT, 7, 0],
    [draw(['..y..', '.yyy.', 'yyyyy']), 1, 1],
    [draw(['y.y.y']), 7, 11],
  ),
  staff: layered(
    [draw(['.w.w.', 'w...w', '.....', 'w...w', '.w.w.']), 0, 8],
    [draw(['....p', '..p..', 'p....']), 4, 6],
    [solid(['.........', '....y....', '....x....', '..y.x.y..', '.yxxxxxy.', '..y.x.y..', '....x....', '....y....', '.........']), 5, 0],
    [draw(['y']), 11, 10],
    [draw(['y']), 2, 3],
  ),
  bow: layered(
    [layered([loop(8, 8, 6, 180, 305)], [draw(['xxxxx', '.xxx.', '..x..']), 0, 8]).outline('ink')],
    [BOOT, 4, 5],
  ),
  orb: layered(
    [draw(['..P...', '.PqP..', 'PqqqP.', '.PqP.P', '..P...']), 0, 3],
    [draw(['.P.', 'PqP', '.P.']), 1, 10],
    [solid([
      '.........',
      '..pppp...',
      '.pPPPPp..',
      '.PxPPxP..',
      '.PPPPPP..',
      '.pPPPPq..',
      '.qPPPPq..',
      '.q.qP.q..',
      '.........',
    ]), 5, 2],
    [draw(['P.P.P']), 6, 12],
  ),
  beads: layered(
    [solid(['.........', '..zs.....', '..zs.....', '..jJ.....', '..zsss...', '..zssssS.', '..SSSSSS.', '.........']), 2, 0],
    [solid([
      '..............',
      '...xxx...xx...',
      '.xxxxxxxxxxxx.',
      '.xxxxxxxxxxxw.',
      '..wwxxxxwwxw..',
      '..............',
    ]), 0, 8],
    [draw(['y']), 12, 3],
    [draw(['y']), 1, 5],
  ),
};

const KEYS = {
  glaive: 'glaive_stride',
  katana: 'katana_glide',
  twin: 'twin_roll',
  great: 'great_march',
  guard: 'guard_advance',
  staff: 'staff_blink',
  bow: 'bow_backstep',
  orb: 'orb_miststep',
  beads: 'beads_cloudstep',
};

export const moveIcons = Object.fromEntries(
  Object.entries(drawings).map(([group, drawing]) => [
    KEYS[group],
    plate(PLATES[group], new Canvas(INNER, INNER).blit(drawing)),
  ]),
);
