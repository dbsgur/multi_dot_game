import { h } from './dom';

/** 백틱으로 감싼 말을 키 모양으로 바꾼다. "`Q`로 바꿉니다" */
export function withKeys(text: string): (Node | string)[] {
  return text.split('`').map((part, i) => (i % 2 === 0 ? part : h('kbd', {}, part)));
}
