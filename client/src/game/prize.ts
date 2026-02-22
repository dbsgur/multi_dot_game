import type { ServerMsg, ServerMsgOf } from '../net/protocol';
import { BOSS, ITEMS, type Item } from './data';
import { RARE } from './gear';

/** "+11 경험치", "+3 골드". 받지 않은 것은 뺀다. */
export function gainsOf({ exp, gold }: Pick<ServerMsgOf<'Reward'>, 'exp' | 'gold'>): string[] {
  return [...(exp > 0 ? [`+${exp} 경험치`] : []), ...(gold > 0 ? [`+${gold} 골드`] : [])];
}

/** 이 프레임에서 새로 얻은 희귀 장비. */
export function raresIn(msgs: readonly ServerMsg[]): Item[] {
  return lootIn(msgs).filter(({ grade }) => grade === RARE);
}

/** 접속할 때 이미 있던 장비는 `Loot`으로 오지 않는다. */
function lootIn(msgs: readonly ServerMsg[]): Item[] {
  return msgs.flatMap((msg) => (msg.type === 'Loot' ? (ITEMS.get(msg.item) ?? []) : []));
}

/** 보스가 쓰러진 프레임에서 내가 받은 보상. 받지 못했거나 보스가 그냥 떠났으면 null. */
export function bossPrize(msgs: readonly ServerMsg[]): string | null {
  // 일반 몬스터는 가장 센 것도 골드를 이만큼 주지 않는다.
  const reward = msgs.find(
    (msg) => msg.type === 'Reward' && msg.gold >= BOSS.reward_gold_per_level,
  );
  if (reward?.type !== 'Reward') return null;
  return [...gainsOf(reward), ...lootIn(msgs).map(({ name }) => name)].join('  ');
}
