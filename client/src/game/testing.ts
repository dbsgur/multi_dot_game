import { Dir, type ServerMsg, type ServerMsgOf } from '../net/protocol';
import { MAP_SIZE, WorldMap } from './map';
import { type Monster, World } from './world';

/** 시험에서 내 캐릭터의 번호. */
export const ME = 7;
/** 초급 사냥터의 풀밭. 시험용 맵은 모두 걸을 수 있다. */
export const FIELD = { x: 160, y: 128 };

export function welcome(job: number, at = FIELD): ServerMsg {
  return {
    type: 'Welcome', version: 1, self_id: ME, map_hash: 1, ...at, dir: Dir.Down, job, guest: true,
    admin: false, name: '나그네',
  };
}

export function stats(change: Partial<ServerMsgOf<'Stats'>> = {}): ServerMsgOf<'Stats'> {
  return {
    type: 'Stats', level: 1, exp: 0, exp_need: 20, hp: 72, max_hp: 72, mp: 22, max_mp: 22, atk: 10,
    def: 3, gold: 0, hp_potion: 0, mp_potion: 0, ...change,
  };
}

/** 내 자리에서 `dx`, `dy`만큼 떨어진 먹물방울. */
export function inkDrop(id: number, dx: number, dy = 0): ServerMsg {
  const { x, y } = FIELD;
  return { type: 'EnterMonster', id, kind: 1, x: x + dx, y: y + dy, dir: Dir.Left, hp_pct: 100 };
}

/** 시각 `now`에 틱 하나로 묶어 보낸다. */
export function receive(world: World, now: number, ...msgs: ServerMsg[]): void {
  world.apply({ tick: now / 100, msgs }, now);
}

export function worldWith(job: number, ...msgs: ServerMsg[]): World {
  const world = new World(new WorldMap(new Uint8Array(MAP_SIZE * MAP_SIZE)));
  receive(world, 1000, welcome(job), stats(), ...msgs);
  return world;
}

export function monsterOf(world: World, id: number): Monster {
  return world.entities.get(id) as Monster;
}
