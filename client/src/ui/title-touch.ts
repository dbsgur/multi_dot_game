import { h, setText } from './dom';

/** 자판이 없는 기기인지. 닉네임을 받기 전에 알려서 만들고 나서야 못 걷는 일이 없게 한다. */
export function isTouchOnly(): boolean {
  return matchMedia('(hover: none) and (pointer: coarse)').matches;
}

export function touchNotice(proceed: () => void): HTMLElement {
  const link = location.origin + location.pathname;
  const done = h('p', { className: 'title-note', attrs: { role: 'status' } }, link);
  const copy = h('button', { className: 'button primary', type: 'button' }, '링크 복사');
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(link);
      setText(done, '복사했습니다. PC로 보내서 열어 주세요.');
    } catch {
      setText(done, `복사하지 못했습니다. 이 주소를 PC에서 열어 주세요: ${link}`);
    }
  };
  const go = h('button', { className: 'button quiet', type: 'button' }, '키보드가 있어요');
  go.onclick = proceed;
  return h(
    'section',
    { className: 'title-form', attrs: { 'aria-label': 'PC에서 열어 주세요' } },
    h('h2', {}, 'PC에서 열어 주세요'),
    h('p', { className: 'title-note' }, '걷고 싸우는 데 키보드가 필요합니다.'),
    copy,
    done,
    go,
  );
}
