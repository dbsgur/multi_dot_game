import { Board } from './lib/board.mjs';

const TILE = 16;
const SCALE = 3;

const LEGEND = {
  '.': 'grass', f: 'flowers', p: 'path', P: 'plaza', w: 'water', T: 'tree', R: 'rock', W: 'wall', H: 'house',
  d: 'dry_grass', D: 'dirt', X: 'dead_tree', a: 'ash', c: 'cracked', K: 'dark_tree', A: 'altar', b: 'bridge',
  s: 'shop_npc', m: 'smith_npc', F: 'fence',
};

const MAP = [
  'TTTTTTTTTTTTTTTTTTTTTTwwwTTTddXdddaaKKaK',
  'TWWWWWWWWWWWWWWWWT.TT.wwwT..dddddXaaaaKK',
  'TWHHHHHPPPHHHHPPW..f...www..ddDDddaaaccK',
  'TWHHHHHPPPHHHHPPW.fff..www.RdDDDddaaacca',
  'TWHHHHHPPPHHHHPPW..f....www.dDDdddaRaaac',
  'TWPPPPPPPPPPPPPPW....R..www.ddDdXdaaaaaa',
  'TWPPPsPPPPPmPPPPW.......www..dDdddaaaKaa',
  'TWPPPPPPPPPPPPPPpppppppppbbbppDDDDdaacaa',
  'TWPPPPPPPPPPPPPPpppppppppbbbppDDDDdaacaa',
  'TWWWWWWPPWWWWWWWW..p....www..ddDDddaaaaa',
  'TT.....pp......T...p...www...dddDDdaaaaa',
  'T..FFFFpp..f..TT...pp..www..ddddDDdaaaKa',
  'T..f...pp.fff.......p..www.dddXdDDaaaaaa',
  'T.fff..pp..f....R...p...wwwdddddDDaaaaaa',
  'TT.f...pppppppppppppp...www.ddddDDaAAAAA',
  'TT.................p....www.dRdddDaAAAAA',
  'T....T.............p..T.www.dddddDDAAAAA',
  'T...TT....R.....f..p.TT..www.dddddDAAAAA',
  'TT.TTTT.......fff..p.TTT.wwwddXddddAAAAA',
  'TTTTTTTTT....TTT...pTTTTTwwwdddXddcAAAAA',
  'TTTTTTTTTTTTTTTTTT.pTTTTTTwwwXdXXddacaaK',
];

const ACTORS = [
  ['player/swordsman/down/0', 8, 6], ['player/mage/side/1', 13, 7], ['player/mage/down/0', 3, 7],
  ['player/swordsman/side/1', 19, 8, 'flip'], ['player/swordsman/up/0', 7, 12], ['player/mage/up/2', 8, 14],
  ['player/swordsman/attack/side', 12, 16], ['monster/ink_drop/0', 11, 16], ['monster/ink_drop/1', 14, 15],
  ['monster/acorn_sprite/0', 5, 12], ['monster/acorn_sprite/1', 18, 5], ['monster/pinecone_toad/0', 17, 17],
  ['player/mage/attack/down', 20, 12], ['player/dead', 10, 12],
  ['monster/lantern_goblin/0', 30, 4], ['monster/reed_wolf/0', 30, 10], ['monster/reed_wolf/1', 29, 13],
  ['monster/stone_cairn/0', 32, 16], ['player/swordsman/attack/up', 30, 11],
  ['monster/frost_fox/0', 36, 3], ['monster/storm_warrior/0', 38, 6], ['monster/ebony_tiger/0', 36, 10],
  ['monster/ebony_tiger/1', 38, 12], ['boss/ashen_imugi/0', 37, 17], ['player/swordsman/attack/side', 34, 15, 'flip'],
  ['player/mage/side/0', 33, 18, 'flip'],
];

const EFFECTS = [
  ['fx/slash/1', 11, 15.4], ['fx/hit/1', 11, 16], ['fx/fire/2', 29, 13], ['fx/heal/1', 7, 11.5],
  ['fx/guard/1', 34, 14.6], ['fx/slash/1', 30, 10], ['fx/levelup/1', 3, 7, 'feet'],
];

/** 브라우저와 같은 방식으로 좌표를 섞어 변형을 고른다. */
function pick(x, y, count) {
  let hash = Math.imul(x, 0x27d4eb2d) ^ Math.imul(y, 0x165667b1);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  return ((hash ^ (hash >>> 13)) >>> 0) % count;
}

/** 실제 화면에 가깝게 배치해 땅, 집, 캐릭터가 함께 어울리는지 본다. */
export function drawScene(frames) {
  const width = MAP[0].length;
  const variants = (base) => {
    const list = [base];
    while (frames.has(`${base}#${list.length}`)) list.push(`${base}#${list.length}`);
    return list;
  };
  const choose = (base, x, y) => {
    const list = variants(base);
    return list[pick(x, y, list.length)];
  };
  const tileAt = (x, y) => LEGEND[MAP[y]?.[x]];
  const board = new Board(width * TILE, MAP.length * TILE, 'ink');
  const drawAt = (name, px, py, flip) => {
    const { canvas, anchor } = frames.get(name);
    const shown = flip ? canvas.flipX() : canvas;
    board.draw(shown, Math.round(px - anchor.x * canvas.width), Math.round(py - anchor.y * canvas.height));
  };

  const standing = [];
  MAP.forEach((row, y) => {
    if (row.length !== width) throw new Error(`scene row ${y} is ${row.length} wide, expected ${width}`);
    for (let x = 0; x < width; x++) {
      const tile = tileAt(x, y);
      const isFront = tile === 'house' && tileAt(x, y + 1) !== 'house';
      const ground = tile === 'rock' ? tileAt(x - 1, y) : tile;
      if (!isFront) drawAt(choose(`tile/${ground}`, x, y), x * TILE, y * TILE);
      const [px, py] = [x * TILE + TILE / 2, (y + 1) * TILE];
      if (isFront) {
        let [left, right] = [x, x];
        while (tileAt(left - 1, y) === 'house') left--;
        while (tileAt(right + 1, y) === 'house') right++;
        drawAt(x === (left + right) >> 1 ? 'prop/house_front#1' : 'prop/house_front', px, py);
      } else if (tile === 'house' && tileAt(x, y - 1) !== 'house') {
        drawAt('prop/house_ridge', px, py);
      } else if (tile !== 'house' && frames.has(`prop/${tile}`)) {
        standing.push([choose(`prop/${tile}`, x, y), px, py]);
      }
    }
  });

  drawAt('fx/slam_warning/0', 35 * TILE + 8, 17 * TILE + 8);
  for (const [name, x, y, flip] of ACTORS) {
    const [px, py] = [x * TILE + TILE / 2, (y + 1) * TILE];
    if (!name.startsWith('boss/')) drawAt('ui/shadow', px, py - 2);
    if (name === 'monster/ink_drop/0') drawAt('ui/target', px, py - 2);
    standing.push([name, px, py, flip]);
  }
  standing.sort((a, b) => a[2] - b[2]);
  for (const entry of standing) drawAt(...entry);
  for (const [name, x, y, feet] of EFFECTS) drawAt(name, x * TILE + 8, feet ? (y + 1) * TILE : y * TILE + 8);
  return board.enlarged(SCALE).toPng();
}
