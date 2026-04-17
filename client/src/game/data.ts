import itemData from '@shared/data/items.json' with { type: 'json' };
import monsterData from '@shared/data/monsters.json' with { type: 'json' };
import rebirthData from '@shared/data/rebirth.json' with { type: 'json' };
import shopData from '@shared/data/shop.json' with { type: 'json' };
import skillData from '@shared/data/skills.json' with { type: 'json' };
import weaponData from '@shared/data/weapons.json' with { type: 'json' };

/** 무기의 종류. 손에 든 무기의 종류가 능력치와 스킬을 정한다. */
export type Weapon = (typeof weaponData.weapons)[number];

export interface SkillEffect {
  kind: string;
  /** `target`은 맞은 적이나 고른 사람, `self`는 나, `allies`는 범위 안의 모든 유저. */
  to: string;
  value: number;
  ms: number;
}

export interface Skill {
  id: number;
  key: string;
  name: string;
  weapon: number;
  order: number;
  unlock: string;
  mp: number;
  cooldown_ms: number;
  target: string;
  range: number;
  shape: string;
  size: number;
  hits: number;
  power: number;
  effects: SkillEffect[];
  /** 쓰면 내 체력이 최대 체력의 이만큼으로 떨어진다. */
  hp_left?: number;
  /** 이 시간 동안 1초마다 다시 때린다. */
  lasts_ms?: number;
  desc: string;
}

export interface Item {
  id: number;
  key: string;
  name: string;
  tier: number;
  /** `GRADES`의 순서. */
  grade: number;
  slot: string;
  /** 무기가 아니면 null. */
  weapon: number | null;
  level: number;
  atk: number;
  def: number;
  hp: number;
  mp: number;
  sell_price: number;
}

export interface MonsterKind {
  id: number;
  key: string;
  name: string;
  level: number;
  /** 사는 구역의 번호. 보스에게는 없다. */
  zone?: number;
  /** 보스는 함께 싸우는 사람의 수에 따라 달라 여기에 없다. */
  hp?: number;
  atk: number;
  def: number;
  attack_range: number;
  attack_ticks: number;
  move_ticks: number;
  /** 방어력이 아무리 높아도 공격력의 이만큼은 들어온다. */
  min_damage_ratio?: number;
  /** 떨어져서 때릴 때 날아가는 그림. */
  shot?: string;
}

/** 스킬이 열리는 조건. `level`은 그 레벨, `focus`는 그 무기에 쌓인 전념의 수. */
export type Unlock = { by: 'start' } | { by: 'level'; level: number } | { by: 'focus'; count: number };

export const MAX_LEVEL = 30;
export const SKILL_REST_MS = weaponData.skill_rest_ms;
export const SWAP_COOLDOWN_MS = weaponData.swap_cooldown_ms;
export const FOCUS = weaponData.focus;
export const ROLES: Readonly<Record<string, string>> = weaponData.roles;
export const WEAPONS: readonly Weapon[] = weaponData.weapons;
export const GRADES: readonly string[] = itemData.grades;
export const BAG = {
  size: itemData.inventory_size,
  warnAt: itemData.inventory_warn_at,
  autoSellRatio: itemData.auto_sell_ratio,
};
export const SHOP = shopData;
export const REBIRTH = rebirthData;
export const BOSS = monsterData.boss;
/** 바깥 땅에서는 도운 상대에게서 이 칸 안에 있어야 도움 보상을 받는다. */
export const HELP_REACH = monsterData.share.help_reach;

export const MONSTERS = new Map(
  ([...monsterData.monsters, monsterData.boss] as MonsterKind[]).map((monster) => [monster.id, monster]),
);
export const ITEMS = new Map(itemData.items.map((item): [number, Item] => [item.id, item]));
export const SKILLS = new Map(skillData.skills.map((skill): [number, Skill] => [skill.id, skill]));

/** 스킬 칸의 순서대로 늘어놓은 무기마다의 스킬. */
const SKILLS_BY_WEAPON = new Map(
  WEAPONS.map(({ id }) => {
    const mine = [...SKILLS.values()].filter(({ weapon }) => weapon === id);
    return [id, skillData.key_order.map((order) => mine.find((skill) => skill.order === order)!)];
  }),
);

/** `kind`는 무기의 종류 1~9. */
export function weaponOf(kind: number): Weapon {
  return WEAPONS[kind - 1] ?? WEAPONS[0]!;
}

/** 무기 item의 종류. 무기가 아니거나 모르는 item이면 첫째 종류로 본다. */
export function kindOf(item: number): number {
  return ITEMS.get(item)?.weapon ?? 1;
}

/** 적을 노리는 스킬을 바라보는 쪽으로 쓰는 무기인지. 활을 뺀 원거리 무기만 대상을 저절로 고른다. */
export function aimsAhead({ role, key }: Weapon): boolean {
  return role !== 'ranged' || key === 'bow';
}

/**
 * 스킬 칸마다 누르는 키에 적힌 글자. 왼손이 놓이는 두 줄이 여덟 스킬이고, 아홉째가 필살기, 열째가 이동 스킬이다.
 * 자판의 자리(`KeyboardEvent.code`)는 앞에 `Key`를 붙인 것이다.
 */
export const SKILL_KEYS: readonly string[] = ['Q', 'W', 'E', 'R', 'A', 'S', 'D', 'F', 'G', 'Z'];
/** 체력 물약과 마력 물약의 키. */
export const POTION_KEYS = ['X', 'C'] as const;
/** 가까운 상점 주인이나 대장장이에게 말을 거는 키. */
export const TALK_KEY = 'T';
/** 무기걸이의 `place`번째(0부터) 무기를 드는 키. 숫자 줄과 숫자판 어느 쪽이든 된다. */
export const armKey = (place: number): string => `${place + 1}`;

/** 스킬 칸의 순서대로. `SKILL_KEYS`와 짝을 이룬다. */
export function skillsOf(kind: number): readonly Skill[] {
  return SKILLS_BY_WEAPON.get(weaponOf(kind).id)!;
}

/** 아무도 때리지 않고 쓴 사람의 자리만 옮기는 스킬인지. */
export function isMove({ shape }: Pick<Skill, 'shape'>): boolean {
  return shape === 'step' || shape === 'backstep';
}

export function unlockOf({ unlock }: Skill): Unlock {
  const step = Number(unlock.at(-1));
  if (unlock.startsWith('level')) return { by: 'level', level: step * FOCUS.levels_per_band };
  if (unlock.startsWith('focus')) return { by: 'focus', count: step };
  return { by: 'start' };
}

/** 전념을 끝까지 채워야 열리는 스킬인지. */
export function isUltimate(skill: Skill): boolean {
  const unlock = unlockOf(skill);
  return unlock.by === 'focus' && unlock.count === FOCUS.max;
}

/** `focus`는 이 스킬의 무기에 쌓인 전념의 수. */
export function isUnlocked(skill: Skill, level: number, focus: number): boolean {
  const unlock = unlockOf(skill);
  if (unlock.by === 'level') return level >= unlock.level;
  return unlock.by === 'start' || focus >= unlock.count;
}

/** 강화한 만큼 더한 능력치. `docs/weapons.md`의 "강화"와 같은 정수 계산이다. */
export function powerOf(item: Item, plus: number): Pick<Item, 'atk' | 'def' | 'hp' | 'mp'> {
  const { bonus_per_plus, main_min_per_plus } = SHOP.enhance;
  const percent = Math.round(bonus_per_plus * 100);
  const grow = (base: number, main: boolean) => {
    if (base === 0) return 0;
    const step = main ? Math.max(base * percent, main_min_per_plus * 100) : base * percent;
    return base + Math.ceil((step * plus) / 100);
  };
  return {
    atk: grow(item.atk, item.slot === 'weapon'),
    def: grow(item.def, item.slot === 'armor'),
    hp: grow(item.hp, false),
    mp: grow(item.mp, false),
  };
}
