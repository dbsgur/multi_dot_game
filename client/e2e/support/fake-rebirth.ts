import { MAX_LEVEL, WEAPONS } from '../../src/game/data';
import { canPick, gearAfter, needsWeapon, overflowOf, rebirthsOf, stepMsOf, withBoon } from '../../src/game/rebirth';
import { HOME_TOWN, TOWN_CENTER, isInTown, zoneAt } from '../../src/game/zones';
import { Boon, type ClientMsg, FocusBand, HitKind, RejectCode } from '../../src/net/protocol';
import { sendBag } from './fake-bag';
import { type Member, type Room, boonsOf, fullOf, statsOf, weaponMsg } from './fake-state';
import { moveTo } from './fake-travel';

type RebirthMsg = Extract<ClientMsg, { type: 'Rebirth' }>;

/** 환생. 되지 않으면 까닭을 `Reject`로 알리고 아무것도 바꾸지 않는다. */
export function rebirth(room: Room, member: Member, msg: RebirthMsg): void {
  const code = whyNot(member, msg);
  if (code !== null) return void member.outbox.push({ type: 'Reject', code });
  const { id, nextUid } = member;
  const [weapon, hurt] = [weaponMsg(member), member.hp < fullOf(member).hp];
  const after = gearAfter(member.items, nextUid);
  member.items = after.items.map((stack) => ({ ...stack }));
  if (after.isNew) member.nextUid += 1;
  member.boons = withBoon(member.boons, msg.boon, msg.weapon);
  member.focus.band = FocusBand.None;
  Object.assign(member, { level: 1, exp: 0 });
  const { hp, mp } = fullOf(member);
  Object.assign(member, { hp, mp });
  const { boons } = member;
  room.broadcast({ type: 'Reborn', id, rebirths: rebirthsOf(boons), step_ms: stepMsOf(boons) });
  const shown = weaponMsg(member);
  if (shown.item !== weapon.item || shown.plus !== weapon.plus) room.broadcast(shown);
  if (hurt) {
    room.broadcast({ type: 'Hit', src: id, dst: id, amount: 0, kind: HitKind.Heal, hp_pct: 100 });
  }
  sendBag(member);
  member.outbox.push({ type: 'Focus', ...member.focus }, boonsOf(member), statsOf(member));
  if (zoneAt(member.x, member.y) !== HOME_TOWN) moveTo(room, member, TOWN_CENTER);
}

function whyNot({ x, y, level, boons, items }: Member, { boon, weapon }: RebirthMsg): number | null {
  if (!isInTown(x, y)) return RejectCode.OutOfRange;
  if (level < MAX_LEVEL) return RejectCode.LevelTooLow;
  const known = Object.values<number>(Boon).includes(boon);
  const fits = needsWeapon(boon) ? weapon >= 1 && weapon <= WEAPONS.length : weapon === 0;
  if (!known || !fits) return RejectCode.NotFound;
  if (!canPick(boons, boon, weapon)) return RejectCode.MaxBoon;
  return overflowOf(gearAfter(items)) > 0 ? RejectCode.InventoryFull : null;
}
