import { RejectCode } from './net/protocol';

export const REJECT_TEXT: Readonly<Record<number, string>> = {
  [RejectCode.OutOfRange]: '너무 멀리 있습니다.',
  [RejectCode.NotEnoughMp]: '마력이 부족합니다.',
  [RejectCode.Cooldown]: '아직 쓸 수 없습니다.',
  [RejectCode.SkillLocked]: '아직 배우지 않은 스킬입니다.',
  [RejectCode.NotInTown]: '마을에서만 할 수 있습니다.',
  [RejectCode.NotEnoughGold]: '골드가 부족합니다.',
  [RejectCode.InventoryFull]: '가방이 가득 찼습니다.',
  [RejectCode.WrongJob]: '이 직업은 쓸 수 없는 장비입니다.',
  [RejectCode.LevelTooLow]: '레벨이 부족합니다.',
  [RejectCode.MaxEnhance]: '더 강화할 수 없습니다.',
  [RejectCode.ChatLimit]: '말이 너무 빠릅니다. 잠시 뒤에 다시 보내 주세요.',
  [RejectCode.Muted]: '지금은 대화할 수 없습니다.',
  [RejectCode.NoPotion]: '물약이 없습니다.',
  [RejectCode.NotFound]: '대상을 찾을 수 없습니다.',
};
