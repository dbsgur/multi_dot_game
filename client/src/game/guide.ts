import { Slot } from '../net/protocol';
import { ITEMS, MAX_LEVEL, POTION_KEYS, SHOP, kindOf, powerOf } from './data';
import { bagOf, isBetter } from './gear';
import { canWear, rebirthsOf } from './rebirth';
import type { ItemStack, Stats, World } from './world';
import { HOME_TOWN, ZONES, type Zone, zoneAt } from './zones';

/** 화면에 띄울 안내 한 줄. */
export interface Hint {
  id: string;
  title: string;
  /** 백틱으로 감싼 말은 키 이름이다. */
  text: string;
}

const WALK_TILES = 3;
/** 첫 전념 구간이 시작되는 레벨. 그 전에는 무엇을 써도 된다. */
const FREE_UNTIL = 5;
/** 물약, 옷, 강화처럼 살아남는 데 필요한 것은 이 레벨까지 알려 준다. */
const BASICS_UNTIL = 10;
const POTION_PRICE = SHOP.entries.find(({ type }) => type === 'hp_potion')!.price;
const ARMOR_PRICE = cheapest('armor');
const WEAPON_PRICE = cheapest('weapon');
/** 1단계 장비를 +3까지 올리는 데 드는 골드. */
const ENHANCE_GOLD = 180;
const HEAL_PERCENT = Math.round(SHOP.potion.heal_ratio * 100);

/** 안내의 조건이 보는 것. */
interface Situation {
  stats: Stats;
  /** 환생한 횟수. */
  rebirths: number;
  /** 처음부터 몇 칸 걸었는지. */
  walked: number;
  zone: Zone | undefined;
  main: ItemStack | undefined;
  spare: ItemStack | undefined;
  armor: ItemStack | undefined;
  items: readonly ItemStack[];
}

interface Lesson {
  id: string;
  title: string;
  text(now: Situation): string;
  /** 때가 됐고 아직 할 일을 하지 않았으면 참. */
  wants(now: Situation): boolean;
  /** 되풀이되는 일이면, 이번 것이 해결됐는지. 해결된 뒤에 또 때가 되면 다시 띄운다. */
  solved?(now: Situation): boolean;
}

/** 한 번도 싸우지 않은 처음 온 사람인지. 환생한 사람은 이미 다 안다. */
const untouched = ({ stats, rebirths }: Situation) =>
  stats.level === 1 && stats.exp === 0 && rebirths === 0;
const slotOf = ({ item }: ItemStack) => ITEMS.get(item)?.slot;
const tierOf = (stack: ItemStack | undefined) => (stack && ITEMS.get(stack.item)?.tier) ?? 0;
const kindsOf = (items: readonly ItemStack[]) =>
  new Set(items.filter((stack) => slotOf(stack) === 'weapon').map(({ item }) => kindOf(item)));
/** 지금 낄 수 있는 장비인지. */
const fits = ({ stats, rebirths }: Situation, stack: ItemStack) =>
  canWear(rebirths, stats.level, ITEMS.get(stack.item)!.level);
/** 가방에 있고 지금 입을 수 있는 옷이 있는지. */
const hasWearable = (now: Situation) =>
  now.items.some((stack) => stack.slot === Slot.Bag && slotOf(stack) === 'armor' && fits(now, stack));
/** 가방에 있고 지금 낄 수 있는, 낀 것보다 좋은 2단계 이상의 무기나 갑옷이 있는지. */
const hasBetterTier = (now: Situation) =>
  bagOf(now.items).some((stack) => tierOf(stack) >= 2 && fits(now, stack) && isBetter(now.items, stack));
const attackOf = ({ item, plus }: ItemStack) => powerOf(ITEMS.get(item)!, plus).atk;

/** 위에 있을수록 먼저 보여 준다. `docs/accounts.md`의 "첫 안내" 표와 순서가 같다. */
const LESSONS: readonly Lesson[] = [
  {
    id: 'potion',
    title: '물약',
    text: ({ stats }) =>
      `\`${POTION_KEYS[0]}\`를 누르면 물약으로 체력이 ${HEAL_PERCENT}% 찹니다 (${stats.hp_potion}개 있음)`,
    wants: ({ stats }) =>
      stats.level <= BASICS_UNTIL &&
      stats.hp_potion > 0 &&
      stats.hp > 0 &&
      stats.hp < stats.max_hp / 2,
  },
  {
    id: 'no_potion',
    title: '물약 사기',
    text: () => `체력 물약이 떨어졌습니다. 마을 광장 북쪽 상점에서 삽니다 (${POTION_PRICE}골드)`,
    wants: ({ stats }) =>
      stats.level <= BASICS_UNTIL && stats.hp_potion === 0 && stats.gold >= POTION_PRICE,
    solved: ({ stats }) => stats.hp_potion > 0,
  },
  {
    id: 'walk',
    title: '걷기',
    text: () => '방향키를 누르고 있으면 걷습니다.',
    wants: (now) => untouched(now) && now.walked < WALK_TILES,
  },
  {
    id: 'leave_town',
    title: '사냥터로',
    text: () =>
      '마을에서는 싸울 수 없습니다. 네 방향의 문 중 어디로 나가도 약한 몬스터가 있습니다.',
    // 바깥의 안전지대 둘레에는 약한 몬스터가 없다.
    wants: (now) => untouched(now) && now.zone === HOME_TOWN,
  },
  {
    id: 'attack',
    title: '싸우기',
    text: () =>
      '몬스터 가까이에서 `Space`를 누르고 있으면 공격합니다. 누른 채 `Q`, `W` 스킬도 눌러 보세요.',
    wants: untouched,
  },
  {
    id: 'wear_armor',
    title: '옷 입기',
    text: () => '가방(`I`)에서 옷을 입으세요.',
    wants: (now) => now.stats.level <= BASICS_UNTIL && now.armor === undefined && hasWearable(now),
  },
  {
    id: 'armor',
    title: '옷 사기',
    text: () => `마을 광장 북쪽 상점에서 먼저 옷을 사세요 (${ARMOR_PRICE}골드)`,
    wants: (now) =>
      now.stats.level <= BASICS_UNTIL &&
      now.stats.gold >= ARMOR_PRICE &&
      now.armor === undefined &&
      !hasWearable(now),
  },
  {
    id: 'second_weapon',
    title: '다른 무기',
    text: () =>
      `${FREE_UNTIL}레벨 전에는 무엇을 써도 됩니다. 상점에서 다른 무기도 써 보세요 (${WEAPON_PRICE}골드)`,
    wants: ({ stats, rebirths, items, armor }) =>
      rebirths === 0 &&
      stats.level < FREE_UNTIL &&
      stats.gold >= WEAPON_PRICE &&
      armor !== undefined &&
      kindsOf(items).size === 1,
  },
  {
    id: 'spare',
    title: '예비 무기',
    text: () => '가방(`I`)에서 새 무기를 예비 칸에 끼우고 숫자 키 `1` `2`로 바꿔 듭니다.',
    wants: ({ stats, rebirths, items, spare }) =>
      rebirths === 0 &&
      stats.level < FREE_UNTIL &&
      spare === undefined &&
      kindsOf(items).size > 1,
  },
  {
    id: 'better_weapon',
    title: '더 좋은 무기',
    text: () => '더 좋은 무기입니다. 가방(`I`)에서 바꿔 끼우세요.',
    wants: (now) => {
      const { stats, items, main } = now;
      return (
        stats.level < FREE_UNTIL &&
        main !== undefined &&
        items.some(
          (stack) =>
            stack.slot === Slot.Bag &&
            slotOf(stack) === 'weapon' &&
            kindOf(stack.item) === kindOf(main.item) &&
            fits(now, stack) &&
            attackOf(stack) > attackOf(main),
        )
      );
    },
  },
  {
    id: 'enhance',
    title: '강화',
    text: () => '대장간 강화는 +3까지 꼭 성공합니다.',
    wants: ({ stats, main }) =>
      stats.gold >= ENHANCE_GOLD &&
      stats.level >= FREE_UNTIL &&
      stats.level <= BASICS_UNTIL &&
      tierOf(main) === 1 &&
      main!.plus === 0,
  },
  {
    id: 'second_tier',
    title: '새 장비',
    text: (now) =>
      hasBetterTier(now)
        ? '가방(`I`)에 더 좋은 장비가 있습니다. 바꿔 끼우세요.'
        : '마을 상점에 새 무기와 갑옷이 있습니다. 지금 장비로 중급 구역은 위험합니다.',
    wants: wantsNewTier,
    // 다음 단계는 21레벨에 다시 알린다.
    solved: (now) => !wantsNewTier(now),
  },
  {
    id: 'rebirth',
    title: '환생',
    text: () =>
      '`O`를 누르면 어디서든 환생할 수 있습니다. 1레벨로 돌아가는 대신 힘 하나를 영영 얻습니다. 급하지 않습니다.',
    wants: ({ stats, rebirths }) => stats.level >= MAX_LEVEL && rebirths === 0,
  },
  {
    id: 'next_land',
    title: '다음 땅',
    text: ({ rebirths }) => {
      const { realm, name, rebirths: advised } = nextLand(rebirths);
      const land =
        rebirths < advised
          ? `다음은 ${realm}입니다. 환생 ${advised}번부터 권합니다.`
          : `이제 ${realm} ${name}에서 싸울 만합니다.`;
      return `${land} 어디인지는 지도(\`M\`)에 있습니다.`;
    },
    wants: ({ stats, rebirths, zone }) =>
      stats.level >= MAX_LEVEL && (zone?.rebirths ?? 0) < nextLand(rebirths).rebirths,
  },
];

/** 바깥 사냥터. 쉬운 것부터 차례로 있다. */
const OUTER_LANDS = ZONES.filter((zone): zone is Zone & { rebirths: number } => zone.rebirths !== undefined);

/** 지금 환생 횟수에 맞는 사냥터. 아직 없으면 첫 사냥터다. */
function nextLand(rebirths: number) {
  return OUTER_LANDS.findLast((zone) => zone.rebirths <= rebirths) ?? OUTER_LANDS[0]!;
}

/** 새 장비를 살 때가 됐거나, 더 좋은 것이 가방에서 놀고 있는지. */
function wantsNewTier(now: Situation): boolean {
  const { stats, main, armor } = now;
  return stats.level >= 11 && (tierOf(main) <= 1 || tierOf(armor) <= 1 || hasBetterTier(now));
}

function cheapest(slot: string): number {
  const sells = ({ item }: { item?: number }) => item !== undefined && ITEMS.get(item)?.slot === slot;
  return Math.min(...SHOP.entries.filter(sells).map(({ price }) => price));
}

/** 한 번에 한 줄씩 할 일을 알려 준다. 하고 나면 사라지고, 되풀이되는 일이 아니면 접속마다 한 번만 한다. */
export class Guide {
  hint: Hint | null = null;
  private from: { x: number; y: number } | null = null;
  private readonly begun = new Set<string>();
  private readonly finished = new Set<string>();
  private rebirths = 0;

  update(world: World): void {
    const { me, stats, inventory: items } = world;
    if (!stats || items.length === 0) return;
    this.from ??= { x: me.x, y: me.y };
    const rebirths = rebirthsOf(world.boons);
    if (rebirths > this.rebirths) {
      // 새 삶에서는 옷 입기와 강화도 처음부터 다시 할 일이다.
      this.begun.clear();
      this.finished.clear();
      this.rebirths = rebirths;
    }
    const now: Situation = {
      stats,
      rebirths,
      walked: Math.abs(me.x - this.from.x) + Math.abs(me.y - this.from.y),
      zone: zoneAt(me.x, me.y),
      main: world.worn(Slot.Main),
      spare: world.worn(Slot.Spare),
      armor: world.worn(Slot.Armor),
      items,
    };
    let shown: Lesson | null = null;
    for (const lesson of LESSONS) {
      if (lesson.solved?.(now)) this.finished.delete(lesson.id);
      if (this.finished.has(lesson.id)) continue;
      const wanted = lesson.wants(now);
      if (wanted) shown ??= lesson;
      // 싸우다 쓰러져 마을에서 깨어나면 다시 나가는 길부터 알려 준다.
      else if (this.begun.has(lesson.id) && !lesson.solved && lesson.id !== 'leave_town') {
        this.finished.add(lesson.id);
      }
    }
    if (shown) this.begun.add(shown.id);
    this.hint = shown && { id: shown.id, title: shown.title, text: shown.text(now) };
  }

  /** 읽었으니 이번 접속에서는 다시 띄우지 않는다. */
  dismiss(): void {
    if (this.hint) this.finished.add(this.hint.id);
    this.hint = null;
  }
}
