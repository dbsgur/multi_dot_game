const HANGUL_FIRST = 0xac00;
const HANGUL_LAST = 0xd7a3;
/** 숫자를 우리말로 읽었을 때 받침이 있는 것. 영, 일, 삼, 육, 칠, 팔. */
const CLOSED_DIGITS = '013678';

/** 받침에 맞는 조사를 붙인다. `josa('오브', '을', '를')`은 "오브를". */
export function josa(word: string, closed: string, open: string): string {
  return word + (endsClosed(word) ? closed : open);
}

function endsClosed(word: string): boolean {
  const last = word.at(-1) ?? '';
  const code = last.charCodeAt(0);
  if (code >= HANGUL_FIRST && code <= HANGUL_LAST) return (code - HANGUL_FIRST) % 28 !== 0;
  return CLOSED_DIGITS.includes(last) && last !== '';
}
