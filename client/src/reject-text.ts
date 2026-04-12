import { Refusal } from './game/combat';

/** 서버의 거절과, 보내기 전에 막은 이유. */
export const REJECT_TEXT: Readonly<Record<number, string>> = {
  [Refusal.OutOfRange]: '너무 멀리 있습니다.',
  [Refusal.NotEnoughMp]: '마력이 부족합니다.',
  [Refusal.Cooldown]: '아직 쓸 수 없습니다.',
  [Refusal.SkillLocked]: '아직 열리지 않은 스킬입니다.',
  [Refusal.NotInTown]: '안전 구역에서는 공격할 수 없습니다.',
  [Refusal.NotEnoughGold]: '골드가 부족합니다.',
  [Refusal.InventoryFull]: '가방이 가득 찼습니다.',
  [Refusal.InCombat]: '싸운 지 5초가 지나야 장비를 바꿀 수 있습니다.',
  [Refusal.LevelTooLow]: '레벨이 부족합니다.',
  [Refusal.MaxEnhance]: '더 강화할 수 없습니다.',
  [Refusal.ChatLimit]: '말이 너무 빠릅니다. 잠시 뒤에 다시 보내 주세요.',
  [Refusal.NoPotion]: '물약이 없습니다. 상점에서 살 수 있습니다.',
  [Refusal.NotFound]: '지금은 공격할 수 없는 대상입니다.',
  [Refusal.NoSpare]: '예비 무기가 없습니다. 가방에서 예비 칸에 끼워 주세요.',
  [Refusal.PotionFull]: '물약을 더 가질 수 없습니다.',
  [Refusal.AlreadyFull]: '이미 가득 차 있습니다.',
  [Refusal.BlockLimit]: '차단은 100명까지 할 수 있습니다.',
  [Refusal.MaxBoon]: '이 은혜는 더 고를 수 없습니다.',
  [Refusal.NoTarget]: '닿는 곳에 몬스터가 없습니다.',
  [Refusal.TargetFar]: '고른 몬스터가 멀리 있습니다. Esc를 누르면 선택을 풉니다.',
  [Refusal.AllyFar]: '고른 사람이 멀리 있습니다. Esc를 누르면 선택을 풉니다.',
  [Refusal.NothingAhead]: '바라보는 쪽에 닿는 몬스터가 없습니다.',
  [Refusal.Blocked]: '막혀 있어 갈 수 없습니다.',
};
