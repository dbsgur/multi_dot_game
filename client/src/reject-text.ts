import { Refusal } from './game/combat';

/** 서버의 거절과, 보내기 전에 막은 이유. */
export const REJECT_TEXT: Readonly<Record<number, string>> = {
  [Refusal.OutOfRange]: '너무 멀리 있습니다.',
  [Refusal.NotEnoughMp]: '마력이 부족합니다.',
  [Refusal.Cooldown]: '아직 쓸 수 없습니다.',
  [Refusal.SkillLocked]: '아직 배우지 않은 스킬입니다.',
  [Refusal.NotInTown]: '마을에서는 공격할 수 없습니다.',
  [Refusal.NotEnoughGold]: '골드가 부족합니다.',
  [Refusal.InventoryFull]: '가방이 가득 찼습니다.',
  [Refusal.WrongJob]: '이 직업은 쓸 수 없는 장비입니다.',
  [Refusal.LevelTooLow]: '레벨이 부족합니다.',
  [Refusal.MaxEnhance]: '더 강화할 수 없습니다.',
  [Refusal.ChatLimit]: '말이 너무 빠릅니다. 잠시 뒤에 다시 보내 주세요.',
  [Refusal.Muted]: '지금은 대화할 수 없습니다.',
  [Refusal.NoPotion]: '물약이 없습니다.',
  [Refusal.NotFound]: '지금은 공격할 수 없는 대상입니다.',
  [Refusal.NoTarget]: '가까이에 몬스터가 없습니다.',
  [Refusal.TargetFar]: '고른 몬스터가 멀리 있습니다. Esc를 누르면 선택을 풉니다.',
};
