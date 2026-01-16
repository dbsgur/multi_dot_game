import jobData from '@shared/data/jobs.json' with { type: 'json' };
import monsterData from '@shared/data/monsters.json' with { type: 'json' };
import skillData from '@shared/data/skills.json' with { type: 'json' };

export type Job = (typeof jobData.jobs)[number];

export interface Skill {
  id: number;
  key: string;
  name: string;
  job: number;
  slot: number;
  /** 이 레벨부터 쓸 수 있다. */
  level: number;
  mp: number;
  /** `enemy`면 대상을 골라야 하고, `self`면 내 자리에서 쓴다. */
  target: string;
  range: number;
  radius: number;
  power: number;
  cooldown_ms: number;
  heal?: number | undefined;
  duration_ms?: number | undefined;
  desc: string;
}

export const MAX_LEVEL = 30;

const JOBS = new Map(jobData.jobs.map((job) => [job.id, job]));
const DEFAULT_JOB = jobData.jobs[0]!;

export const MONSTERS = new Map(
  [...monsterData.monsters, monsterData.boss].map((monster) => [monster.id, monster]),
);

export const SKILLS = new Map(skillData.skills.map((skill): [number, Skill] => [skill.id, skill]));

export function jobOf(id: number): Job {
  return JOBS.get(id) ?? DEFAULT_JOB;
}

/** 단추 순서대로. */
export function skillsOf(job: number): Skill[] {
  return [...SKILLS.values()].filter((skill) => skill.job === job).sort((a, b) => a.slot - b.slot);
}
