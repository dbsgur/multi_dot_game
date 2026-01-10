import monsterData from '@shared/data/monsters.json' with { type: 'json' };
import { PlayerFlag, type ServerFrame, type ServerMsg } from '../net/protocol';
import type { WorldMap } from './map';
import { STEP_MS, TICK_MS } from './motion';
import { Predictor } from './predictor';
import { type Gait, RemoteMotion } from './remote-motion';
import { TickClock } from './tick-clock';

const MONSTERS = new Map(
  [...monsterData.monsters, monsterData.boss].map((monster) => [monster.id, monster]),
);

const PLAYER_GAIT: Gait = { stepMs: STEP_MS, slackMs: TICK_MS };

export interface Self {
  id: number;
  name: string;
  job: number;
  admin: boolean;
}

export interface Player extends Self {
  kind: 'player';
  motion: RemoteMotion;
}

export interface Monster {
  kind: 'monster';
  id: number;
  name: string;
  key: string;
  motion: RemoteMotion;
}

export type Entity = Player | Monster;

/** 서버가 알려 준 것만으로 만든 화면 상태. 그리는 쪽은 이것을 읽기만 한다. */
export class World {
  self: Self | null = null;
  readonly me: Predictor;
  readonly entities = new Map<number, Entity>();
  private readonly clock = new TickClock();

  constructor(map: WorldMap) {
    this.me = new Predictor((x, y) => map.isWalkable(x, y));
  }

  apply({ tick, msgs }: ServerFrame, now: number): void {
    for (const msg of msgs) this.applyMsg(tick, msg, now);
  }

  private applyMsg(tick: number, msg: ServerMsg, now: number): void {
    switch (msg.type) {
      case 'Welcome':
        this.self = { id: msg.self_id, name: msg.name, job: msg.job, admin: msg.admin };
        this.me.spawn(msg.x, msg.y, msg.dir);
        this.entities.clear();
        break;
      case 'EnterPlayer':
        if (msg.id === this.self?.id) break;
        this.entities.set(msg.id, {
          kind: 'player',
          id: msg.id,
          name: msg.name,
          job: msg.job,
          admin: (msg.flags & PlayerFlag.Admin) !== 0,
          motion: new RemoteMotion(tick, msg.x, msg.y, msg.dir, PLAYER_GAIT),
        });
        break;
      case 'EnterMonster': {
        const monster = MONSTERS.get(msg.kind);
        if (!monster) break;
        this.entities.set(msg.id, {
          kind: 'monster',
          id: msg.id,
          name: monster.name,
          key: monster.key,
          // 몬스터는 서버가 정확한 간격으로 움직인다.
          motion: new RemoteMotion(tick, msg.x, msg.y, msg.dir, {
            stepMs: monster.move_ticks * TICK_MS,
            slackMs: 0,
          }),
        });
        break;
      }
      case 'Leave':
        for (const id of msg.ids) this.entities.delete(id);
        break;
      case 'Moves': {
        // `Pong`은 지난 틱을 달고 아무 때나 오므로 움직임이 든 프레임으로만 시각을 맞춘다.
        this.clock.observe(tick, now);
        const at = this.clock.timeOf(tick);
        for (const { id, x, y, dir } of msg.moves) {
          this.entities.get(id)?.motion.push(tick, x, y, dir, at, now);
        }
        break;
      }
      case 'Teleport':
        if (msg.id === this.self?.id) this.me.teleport(msg.x, msg.y);
        else this.entities.get(msg.id)?.motion.teleport(tick, msg.x, msg.y);
        break;
      case 'StepAck':
        this.me.ack(msg.seq, msg.x, msg.y, msg.ok, now);
        break;
    }
  }
}
