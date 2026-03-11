import { expect, it } from 'vitest';
import { josa } from './josa';

it('받침이 있으면 앞의 것, 없으면 뒤의 것을 붙인다', () => {
  expect(josa('활', '을', '를')).toBe('활을');
  expect(josa('나무 카타나', '을', '를')).toBe('나무 카타나를');
});

it('강화 수치로 끝나면 숫자를 읽은 소리에 맞춘다', () => {
  expect(josa('활 +3', '을', '를')).toBe('활 +3을');
  expect(josa('활 +4', '을', '를')).toBe('활 +4를');
  expect(josa('활 +10', '을', '를')).toBe('활 +10을');
});

it('영문으로 끝나는 이름에는 받침이 없는 것으로 본다', () => {
  expect(josa('hyeok', '을', '를')).toBe('hyeok를');
  expect(josa('', '을', '를')).toBe('를');
});
