import { expect, it } from 'vitest';
import { josa, toward } from './josa';

it('받침이 있으면 앞의 것, 없으면 뒤의 것을 붙인다', () => {
  expect(josa('활', '을', '를')).toBe('활을');
  expect(josa('나무 카타나', '을', '를')).toBe('나무 카타나를');
});

it('강화 수치로 끝나면 숫자를 읽은 소리에 맞춘다', () => {
  expect(josa('활 +3', '을', '를')).toBe('활 +3을');
  expect(josa('활 +4', '을', '를')).toBe('활 +4를');
  expect(josa('활 +10', '을', '를')).toBe('활 +10을');
});

it('가는 곳에는 ㄹ 받침만 받침이 없을 때처럼 붙인다', () => {
  expect(['초보자 마을', '동양 나루터', '하늘 신전'].map(toward)).toEqual([
    '초보자 마을로', '동양 나루터로', '하늘 신전으로',
  ]);
});

it('영문으로 끝나는 이름에는 받침이 없는 것으로 본다', () => {
  expect(josa('sky', '을', '를')).toBe('sky를');
  expect(josa('', '을', '를')).toBe('를');
});
