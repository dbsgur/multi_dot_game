import { eastGear } from './east.mjs';
import { heavenGear } from './heaven.mjs';
import { hellGear } from './hell.mjs';
import { spaceGear } from './space.mjs';
import { westGear } from './west.mjs';

/** 넷째 단계 동양에서 여덟째 단계 우주까지의 무기, 갑옷, 장신구. 모두 외곽선까지 두른 완성 아이콘이다. */
export const gearIcons = { ...eastGear, ...westGear, ...heavenGear, ...hellGear, ...spaceGear };
