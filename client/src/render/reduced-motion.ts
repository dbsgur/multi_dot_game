const query = window.matchMedia('(prefers-reduced-motion: reduce)');

/** 번쩍임과 흔들림을 줄여 달라고 설정한 기기인지. 하는 도중에 바꿔도 바로 따른다. */
export function reducesMotion(): boolean {
  return query.matches;
}
