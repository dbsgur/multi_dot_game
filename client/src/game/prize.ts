import type { ServerMsg, ServerMsgOf } from '../net/protocol';
import { BOSS, ITEMS, type Item } from './data';
import { RARE } from './gear';

/** "+11 경험치", "+3 골드". 받지 않은 것은 뺀다. */
export function gainsOf({ exp, gold }: Pick<ServerMsgOf<'Reward'>, 'exp' | 'gold'>): string[] {
  const gains = [[exp, '경험치'], [gold, '골드']] as const;
  return gains.filter(([amount]) => amount > 0).map(([amount, unit]) => `+${amount.toLocaleString('ko-KR')} ${unit}`);
}

/** 이 프레임에서 새로 얻은 희귀 장비. */
export function raresIn(msgs: readonly ServerMsg[]): Item[] {
  return lootIn(msgs).filter(({ grade }) => grade === RARE);
}

/** 접속할 때 이미 있던 장비는 `Loot`으로 오지 않는다. */
function lootIn(msgs: readonly ServerMsg[]): Item[] {
  return msgs.flatMap((msg) => (msg.type === 'Loot' ? (ITEMS.get(msg.item) ?? []) : []));
}

/** 보스가 쓰러진 프레임에서 `level`이던 내가 받은 보상. 받지 못했거나 보스가 그냥 떠났으면 null. */
export function bossPrize(msgs: readonly ServerMsg[], level: number): string | null {
  // 바깥 땅의 몬스터는 골드를 더 많이도 준다. 보스가 주는 골드는 레벨마다 딱 정해져 있다.
  const reward = msgs.find((msg) => msg.type === 'Reward' && msg.gold === BOSS.reward_gold_per_level * level);
  if (reward?.type !== 'Reward') return null;
  return [...gainsOf(reward), ...lootIn(msgs).map(({ name }) => name)].join('  ');
}
