import { itemOf, nextArm } from '../game/gear';
import { openSlots } from '../game/rebirth';
import type { ItemStack, World } from '../game/world';
import { type ClientMsg, Slot } from '../net/protocol';
import { isTooHigh } from './bag-card';
import { h } from './dom';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import type { Tone } from './menu-window';

export interface Action {
  label: string;
  msg: ClientMsg;
  /** 누를 수 없는 이유. */
  blocked: string | null;
}

/** 고른 장비로 할 수 있는 일. 앞의 것일수록 먼저 권한다. */
export function actionsFor(stack: ItemStack, world: World): Action[] {
  const item = itemOf(stack);
  if (!item) return [];
  const { uid, slot } = stack;
  const equip = (label: string, to: number): Action => ({
    label,
    msg: { type: 'Equip', uid, slot: to },
    blocked: isTooHigh(item, world) ? '레벨이 모자랍니다.' : null,
  });
  const takeOff: Action = { label: '벗기', msg: { type: 'Unequip', uid }, blocked: null };
  const swap = (label: string, from: number): Action => ({
    label, msg: { type: 'Swap', slot: from }, blocked: null,
  });
  const extra = world.boons.slots > 0;
  switch (slot) {
    case Slot.Main: {
      const next = nextArm(world.inventory);
      return next ? [swap(extra ? '다음 무기로 바꾸기 (Q)' : '예비 무기와 바꾸기 (Q)', next.slot)] : [];
    }
    case Slot.Spare:
      return [swap('손의 무기와 바꾸기 (Q)', slot), takeOff];
    case Slot.Bag:
      if (item.slot === 'weapon') {
        const empty = openSlots(world.boons).find((place) => place !== Slot.Main && !world.worn(place));
        return [equip('손에 들기', Slot.Main), equip('예비로 끼우기', empty ?? Slot.Spare)];
      }
      return [equip('끼우기', item.slot === 'armor' ? Slot.Armor : Slot.Accessory)];
    default:
      return item.slot === 'weapon' ? [swap('손에 들기', slot), takeOff] : [takeOff];
  }
}

/** 누르면 보내고, 답이 올 때까지 잠근다. `say`로 보내지 못한 것을 알린다. */
export function actionButtons(
  actions: Action[],
  { lock, send }: MenuContext,
  say: (text: string, tone?: Tone) => void,
): HTMLElement {
  return h(
    'div',
    { className: 'window-actions' },
    ...actions.map(({ label, msg, blocked }, index) => {
      const button = h(
        'button',
        {
          className: index === 0 ? 'button primary' : 'button plain',
          type: 'button',
          disabled: blocked !== null,
          attrs: { 'data-key': `act-${msg.type}-${index}`, ...lock.attrs },
        },
        label,
      );
      button.onclick = () => {
        if (lock.locked) return;
        if (!send(msg)) return say(OFFLINE_TEXT, 'bad');
        say('');
        lock.asked();
      };
      return button;
    }),
  );
}
