import { sprite } from '../../lib/canvas.mjs';
import { wear } from './armors.mjs';
import { RACES, SEXES, drawEars, skull } from './faces.mjs';
import { torso } from './figure.mjs';
import { HAIRS, HAIR_COLORS } from './hairs.mjs';
import { OUTFIT_COLORS, dress } from './outfits.mjs';
import { trinketOf } from './trinkets.mjs';

const FACINGS = ['down', 'up', 'side'];
/** 기억해 두는 머리와 몸의 수. 넘으면 오래된 것부터 버린다. */
const KEPT = 512;

/** 넣은 차례로 오래된 것을 버리는 기억. */
export function remember(limit, make) {
  const kept = new Map();
  return (key, ...args) => {
    let value = kept.get(key);
    if (value === undefined) {
      value = make(...args);
      if (kept.size >= limit) kept.delete(kept.keys().next().value);
    } else {
      kept.delete(key);
    }
    kept.set(key, value);
    return value;
  };
}

/** 머리 모양 하나를 머리 색과 옷 색으로 칠한 것: 방향마다의 머리와 그 밖으로 늘어지는 것들. */
function headOf(race, sex, hair, hairColor, outfitColor) {
  const style = HAIRS[hair];
  const [H, h, o] = HAIR_COLORS[hairColor].tones;
  const [A, B, D] = OUTFIT_COLORS[outfitColor].cloth;
  const legend = { H, h, o, A, B, D, ...style.fixed };
  const draw = (rows) => sprite(rows, legend);
  // 그림이 둘이면 [서 있을 때, 걸음에 흔들릴 때]다.
  const extras = (slot) =>
    Object.fromEntries(
      FACINGS.map((facing) => [
        facing,
        (slot?.[facing] ?? []).map(([rows, x, y]) => [Array.isArray(rows[0]) ? rows.map(draw) : [draw(rows)], x, y]),
      ]),
    );
  const head = Object.fromEntries(
    FACINGS.map((facing) => {
      const canvas = skull(race, sex, facing, { mouth: style.mouth !== false }).blit(draw(style.head[facing]));
      return [facing, style.ears === false ? canvas : drawEars(canvas, race, facing)];
    }),
  );
  return {
    head,
    under: extras(style.under),
    over: extras(style.over),
    top: extras(SEXES[sex].key === 'male' ? { ...style.top, ...mergeBeard(style) } : style.top),
  };
}

/** 수염은 머리보다 앞에 얹는다. 같은 방향에 이미 얹는 것이 있으면 그 뒤에 잇는다. */
function mergeBeard({ top, beard }) {
  if (!beard) return {};
  return Object.fromEntries(Object.entries(beard).map(([facing, list]) => [facing, [...(top?.[facing] ?? []), ...list]]));
}

const heads = remember(KEPT, headOf);
const NO_EXTRAS = { down: [], up: [], side: [] };
const bodies = remember(KEPT, (outfit, color, sex, race, armor) => {
  const [tones, skin] = [OUTFIT_COLORS[color], RACES[race].skin];
  return armor ? wear(armor, tones, SEXES[sex].key, skin) : { ...dress(outfit, color, SEXES[sex].key, skin), extras: NO_EXTRAS };
});

/**
 * `look`의 모습을 한 사람. 무기를 든 자세(`<무기>.mjs`)가 이것을 받아 몸과 머리를 제자리에 놓는다.
 * `look`은 `shared/data/looks.json`의 순서로 적은 번호들이다. `armor`와 `trinket`은 입은 갑옷과 찬 장신구의 key이고, 없으면 비운다.
 * 갑옷을 입으면 고른 옷의 모양은 가려지고 옷 색만 갑옷의 띠와 안감에 남는다. 머리는 갑옷을 입어도 고른 그대로다.
 */
export function personOf({ race, sex, hair, hairColor, outfit, outfitColor }, armor, trinket) {
  const figure = bodies(`${armor ?? outfit},${outfitColor},${sex},${race}`, outfit, outfitColor, sex, race, armor);
  const { head, under, over, top } = heads(`${race},${sex},${hair},${hairColor},${outfitColor}`, race, sex, hair, hairColor, outfitColor);
  const worn = trinket ? trinketOf(trinket) : NO_EXTRAS;

  /**
   * 한 층에 그릴 몸과 머리의 부위들 [그림, x, y]. 뒤에서 앞 순서다.
   * 망토나 날개처럼 자리를 따로 적은 부위(넷째 값)도 섞여 있는데, 그것은 그리는 쪽(`figure.mjs`)이 제 층으로 떼어 낸다.
   * `dx`는 몸 전체를 옆으로 민 만큼, `bob`은 머리가 내려간 만큼이다. 머리만 따로 놓으려면 `headX`, `headY`를 준다.
   * `pose`를 주면 걷는 자세 대신 { legs: [자세, x], body: [자세, x] }로 몸을 놓는다. 두루마기에는 다리가 없어 `legs`를 건너뛴다.
   */
  function parts(facing, step, { dx = 0, bob = 0, headX = dx, headY = 1 + bob, pose } = {}) {
    const sway = step === 1 ? 1 : 0;
    const hung = (slot) => slot[facing].map(([list, x, y]) => [list[Math.min(sway, list.length - 1)], headX + x, headY + y]);
    const bodyX = pose ? pose.body[1] : dx;
    const added = (extras) => extras[facing].map(([list, x, y, role]) => [list[step % list.length], bodyX + x, y, role]);
    const base = pose
      ? [
          ...(figure.legs ? [[figure.legs[pose.legs[0]], pose.legs[1], 21]] : []),
          [figure.body[pose.body[0]], pose.body[1], 14],
        ]
      : torso(figure, facing, step, dx);
    return [...hung(under), ...base, ...added(figure.extras), ...added(worn), ...hung(over), [head[facing], headX, headY], ...hung(top)];
  }

  return { race, skin: RACES[race].skin, parts };
}
