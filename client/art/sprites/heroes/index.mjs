import { beadsHero } from './beads.mjs';
import { bowHero } from './bow.mjs';
import { glaiveHero } from './glaive.mjs';
import { greatShieldHero } from './great-shield.mjs';
import { katanaHero } from './katana.mjs';
import { orbHero } from './orb.mjs';
import { staffHero } from './staff.mjs';
import { swordShieldHero } from './sword-shield.mjs';
import { twinBladesHero } from './twin-blades.mjs';

/** 무기 key → 걷는 그림 아홉 장과 공격 그림 세 장. */
export const heroes = {
  glaive: glaiveHero,
  katana: katanaHero,
  twin_blades: twinBladesHero,
  great_shield: greatShieldHero,
  sword_shield: swordShieldHero,
  staff: staffHero,
  bow: bowHero,
  orb: orbHero,
  beads: beadsHero,
};
