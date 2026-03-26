import { hasVisited } from '../../src/game/travel';
import { SAFE_ZONES, ZONES, centerOf, zoneAt } from '../../src/game/zones';
import { RejectCode } from '../../src/net/protocol';
import type { Member, Room } from './fake-state';

/** 한 번 건너간 뒤 다시 건너갈 수 있을 때까지의 틱. */
const TRAVEL_TICKS = 30;

/** 걷지 않고 자리를 옮긴다. */
export function moveTo(room: Room, member: Member, { x, y }: { x: number; y: number }): void {
  Object.assign(member, { x, y, steps: [] });
  room.broadcast({ type: 'Teleport', id: member.id, x, y });
  visit(member);
}

/** 서 있는 곳이 처음 온 안전지대면 기억하고 알린다. */
export function visit(member: Member): void {
  const zone = zoneAt(member.x, member.y);
  if (!zone?.safe || hasVisited(member.visited, zone)) return;
  member.visited |= 1 << SAFE_ZONES.indexOf(zone);
  member.outbox.push({ type: 'Visited', zones: member.visited });
}

/** 바로 이동. 되지 않으면 까닭을 `Reject`로 알린다. */
export function travel(room: Room, member: Member, zone: number): void {
  const [here, to] = [zoneAt(member.x, member.y), ZONES[zone]];
  const reject = (code: number) => void member.outbox.push({ type: 'Reject', code });
  if (!here?.safe) return reject(RejectCode.OutOfRange);
  if (!to || !hasVisited(member.visited, to)) return reject(RejectCode.NotFound);
  if (to === here) return reject(RejectCode.OutOfRange);
  if (room.tick < member.travelledAt + TRAVEL_TICKS) return reject(RejectCode.Cooldown);
  member.travelledAt = room.tick;
  moveTo(room, member, centerOf(to));
}
