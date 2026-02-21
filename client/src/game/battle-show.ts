import { HitKind, type ServerMsgOf } from '../net/protocol';
import { BOSS, SKILLS, type Skill, kindOf, weaponOf } from './data';
import type { NumberTone } from './effects';
import type { FxKind } from './fx';
import { type Pose, facing, turnFromRight } from './motion';
import { COMBO_GAP_MS, DASH_MS, SHOWS, type Show, Stage, showBlow } from './skill-show';
import { distance } from './targeting';
import type { Character, World } from './world';

/** 보스가 이보다 먼 사람을 때리면 날아가는 그림을 그린다. */
const BOSS_REACH = 2;
const BOSS_SHOT: FxKind = 'bolt_fire';
/** 내려치기의 피해는 예고한 때에서 이만큼까지 어긋나 올 수 있다. */
const SLAM_JITTER_MS = 250;

/** 이번 프레임에 쓴 스킬 하나. 뒤따라오는 `Hit`과 `Status`를 이것에 맞춰 그린다. */
interface Cast {
  skill: Skill;
  show: Show;
  /** 맞은 것으로 보일 때. */
  landsAt: number;
  /** 대상마다 지금까지 맞은 횟수. */
  hits: Map<Character, number>;
  /** 이미 효과를 그린 대상. */
  touched: Set<Character>;
}

/** 서버의 전투 메시지를 이펙트와 숫자로 바꾼다. 판정에는 관여하지 않는다. */
export class BattleShow {
  private readonly casts = new Map<Character, Cast>();

  constructor(private readonly world: World) {}

  /** 프레임마다 처음에 부른다. */
  begin(): void {
    this.casts.clear();
  }

  skill({ src, skill: id, x, y }: ServerMsgOf<'SkillFx'>, now: number): void {
    const { world } = this;
    const skill = SKILLS.get(id);
    if (!skill) return;
    const caster = world.find(src) ?? null;
    const from: Pose = caster
      ? world.poseOf(caster, now)
      : { x, y, dir: 0, frame: 0, walking: false };
    const stage = new Stage(world.effects, skill, caster, from, { x, y }, now, caster?.kind !== 'self');
    if (caster && caster.kind !== 'self') world.swing(caster, stage.dir, now);
    const show = SHOWS[skill.key] ?? {};
    const landsAt = now + (show.cast?.(stage) ?? 0);
    if (!caster) return;
    const cast: Cast = { skill, show, landsAt, hits: new Map(), touched: new Set() };
    this.casts.set(caster, cast);
    if (show.ally) this.touch(caster, cast, now);
    // 마력을 채운 것은 따로 알려 주지 않으므로 거리로 안다.
    if (skill.effects.some(({ kind }) => kind === 'mana')) {
      for (const other of [world.self!, ...world.entities.values()]) {
        const near = distance(world.placeOf(other), { x, y }) <= skill.size;
        if (other.kind !== 'monster' && !other.dead && near) this.touch(other, cast, now);
      }
    }
  }

  hit({ src, dst, amount, kind }: ServerMsgOf<'Hit'>, now: number): void {
    const { world } = this;
    const attacker = world.find(src);
    const victim = world.find(dst);
    if (kind === HitKind.Heal) {
      if (victim) this.heal(victim, attacker, src === dst, amount, now);
      return;
    }
    if (kind === HitKind.OverTime) {
      if (victim?.kind === 'self') this.write(victim, `-${amount}`, 'taken', now);
      else if (victim && attacker?.kind === 'self') this.write(victim, `${amount}`, 'ticked', now);
      return;
    }
    const onBoss = victim?.kind === 'monster' && victim.key === BOSS.key;
    // 보이지 않는 사람들이 때린 것까지 그리면 보스가 그림에 파묻힌다.
    if (onBoss && !attacker) return;
    let landsAt = now;
    if (kind === HitKind.Skill) landsAt = this.skillHit(attacker, victim, now);
    else if (attacker && victim) landsAt = this.blow(attacker, victim, now);
    if (!victim) return;
    if (kind === HitKind.Blocked) {
      if (victim.kind === 'self') this.write(victim, `막음 ${amount}`, 'blocked', landsAt);
      return;
    }
    // 여럿이 함께 때리므로, 남이 때렸을 때도 번쩍이면 보스가 내내 하얗다.
    if (!onBoss || attacker?.kind === 'self') victim.hurtAt = landsAt;
    if (victim.kind === 'self') this.write(victim, `-${amount}`, 'taken', landsAt);
    else if (attacker?.kind === 'self') {
      if (kind === HitKind.Skill) this.write(victim, `${amount}!`, 'strong', landsAt);
      else this.write(victim, `${amount}`, 'dealt', landsAt);
    }
  }

  /** 효과가 새로 걸렸다. */
  status(target: Character, src: Character | undefined, good: boolean, now: number): void {
    const cast = src && this.casts.get(src);
    if (cast) this.touch(target, cast, now);
    // 보이지 않는 사람이 걸어 줬어도 나에게 일어난 일은 알 수 있게 한다.
    else if (target.kind === 'self') {
      this.world.effects.add(good ? 'buff' : 'debuff', now, { owner: target });
    }
  }

  /** 뛰어드는 스킬로 옮겨 갔으면 자취를 그리고 미끄러지는 시간을 돌려준다. */
  dash(character: Character, to: { x: number; y: number }, now: number): number | null {
    if (this.casts.get(character)?.skill.shape !== 'dash') return null;
    const { x, y } = this.world.poseOf(character, now);
    const [dx, dy] = [to.x - x, to.y - y];
    const length = Math.hypot(dx, dy);
    if (length === 0) return null;
    // 그림은 3칸 길이이고, 왼쪽 끝이 등에 붙어 온 쪽으로 뻗는다.
    const back = { x: to.x - (dx / length) * 1.75, y: to.y - (dy / length) * 1.75 };
    this.world.effects.add('dash', now + DASH_MS / 2, {
      ...back, ...turnFromRight(-dx, -dy), faint: character.kind !== 'self',
    });
    return DASH_MS;
  }

  write(over: Character, text: string, tone: NumberTone, now: number, by: string | null = null): void {
    this.world.effects.write(text, tone, this.world.poseOf(over, now), now, by);
  }

  private heal(
    victim: Character,
    healer: Character | undefined,
    alone: boolean,
    amount: number,
    now: number,
  ): void {
    if (victim.kind === 'monster') return;
    const cast = healer && this.casts.get(healer);
    // 저절로 회복한 것도 이렇게 온다. 1초마다 오므로 막대만 채운다.
    if (alone && !cast) return;
    if (cast) this.touch(victim, cast, now);
    else if (victim.kind === 'self') this.world.effects.add('heal', now, { owner: victim });
    if (healer?.kind !== 'self' && victim.kind !== 'self') return;
    const by = !alone && victim.kind === 'self' ? healer?.name : null;
    this.write(victim, `+${amount}`, 'healed', now, by);
  }

  private skillHit(attacker: Character | undefined, victim: Character | undefined, now: number): number {
    if (!victim) return now;
    const cast = attacker && this.casts.get(attacker);
    const nth = cast?.hits.get(victim) ?? 0;
    const landsAt = cast ? cast.landsAt + nth * (cast.show.gapMs ?? COMBO_GAP_MS) : now;
    cast?.hits.set(victim, nth + 1);
    const { x, y } = this.world.poseOf(victim, now);
    this.world.effects.add('hit', landsAt, { x, y, faint: attacker?.kind !== 'self' });
    if (cast) this.touch(victim, cast, now);
    return landsAt;
  }

  /** 기본 공격을 그리고, 맞은 것으로 보일 때를 돌려준다. */
  private blow(attacker: Character, victim: Character, now: number): number {
    const { world } = this;
    const from = world.poseOf(attacker, now);
    const { x, y } = world.poseOf(victim, now);
    // 내 자세는 때리겠다고 보낸 순간에 이미 했다.
    if (attacker.kind !== 'self') world.swing(attacker, facing(x - from.x, y - from.y, from.dir), now);
    const faint = attacker.kind !== 'self' && victim.kind !== 'self';
    const stage = new Stage(world.effects, { size: 0, range: 0 }, attacker, from, { x, y }, now, faint);
    if (attacker.kind !== 'monster') return now + showBlow(stage, weaponOf(kindOf(attacker.weapon)).key);
    const far = attacker.key === BOSS.key && distance(from, { x, y }) > BOSS_REACH;
    const landsIn = far && !this.slammed(victim, now) ? stage.fly(BOSS_SHOT) : 0;
    stage.place('hit', landsIn);
    return now + landsIn;
  }

  /** 내려치기에 맞은 것도 보스가 때린 것으로 온다. 떨어진 자리에 있으면 그것에 맞은 것으로 본다. */
  private slammed(victim: Character, now: number): boolean {
    const place = this.world.placeOf(victim);
    return this.world.slams.some(
      (slam) => Math.abs(now - slam.end) <= SLAM_JITTER_MS && distance(place, slam) <= slam.radius,
    );
  }

  /** 스킬이 닿은 대상에게 한 번만 그린다. */
  private touch(target: Character, { show, touched, landsAt }: Cast, now: number): void {
    if (touched.has(target)) return;
    touched.add(target);
    const { effects } = this.world;
    if (target.kind === 'monster') {
      if (!show.foe) return;
      const { x, y } = this.world.poseOf(target, now);
      effects.add(show.foe, landsAt + COMBO_GAP_MS, { x, y, faint: !this.mineIn(target) });
      return;
    }
    const faint = target.kind !== 'self' && !this.mineIn(target);
    for (const kind of show.ally ?? []) effects.add(kind, landsAt, { owner: target, faint });
  }

  /** 내가 이번에 쓴 스킬이 닿았는지. */
  private mineIn(target: Character): boolean {
    const { self } = this.world;
    return self !== null && this.casts.get(self)?.touched.has(target) === true;
  }
}
