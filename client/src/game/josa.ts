const HANGUL_FIRST = 0xac00;
const HANGUL_LAST = 0xd7a3;
/** 숫자를 우리말로 읽었을 때 받침이 있는 것. 영, 일, 삼, 육, 칠, 팔. */
const CLOSED_DIGITS = '013678';

const RIEUL = 8;

/** 받침에 맞는 조사를 붙인다. `josa('오브', '을', '를')`은 "오브를". */
export function josa(word: string, closed: string, open: string): string {
  return word + (endsClosed(word) ? closed : open);
}

/** '로'나 '으로'를 붙인다. ㄹ 받침은 받침이 없을 때처럼 '로'다. `toward('마을')`은 "마을로". */
export function toward(place: string): string {
  return finalOf(place) === RIEUL ? `${place}로` : josa(place, '으로', '로');
}

function endsClosed(word: string): boolean {
  const last = word.at(-1) ?? '';
  const final = finalOf(word);
  if (final !== null) return final !== 0;
  return CLOSED_DIGITS.includes(last) && last !== '';
}

/** 마지막 글자의 받침 번호. 받침이 없으면 0, 한글이 아니면 null. */
function finalOf(word: string): number | null {
  const code = word.charCodeAt(word.length - 1);
  return code >= HANGUL_FIRST && code <= HANGUL_LAST ? (code - HANGUL_FIRST) % 28 : null;
}
