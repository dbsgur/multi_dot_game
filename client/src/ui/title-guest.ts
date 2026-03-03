import { type SavedCharacter, loadCharacter } from '../saved-character';
import { h } from './dom';

/** `goAhead`는 하려는 일. 새로 시작이나 로그인이다. */
export function losingText(goAhead: string, guest: string): string {
  return `${goAhead}하면 게스트 ${guest} 캐릭터로는 다시 돌아올 수 없습니다.`;
}

/**
 * 저장된 게스트를 덮어쓰기 직전에, 보내는 단추가 있던 자리에서 묻는다.
 * 게스트의 토큰은 이 브라우저에만 있어서 덮어쓰면 되찾을 수 없다.
 */
export class GuestGuard {
  readonly element = h('div', { className: 'title-ask', hidden: true });
  /** 잃어도 된다고 한 게스트의 토큰. */
  private agreed: string | null = null;

  constructor(
    private readonly submit: HTMLButtonElement,
    /** 하려는 일. 그래도 하겠다는 단추의 글이기도 하다. */
    private readonly goAhead: string,
    private readonly resume: (character: SavedCharacter) => void,
  ) {}

  /** 물어보느라 멈춰야 하면 true. 다른 탭에서 방금 만들었을 수 있어 누르는 순간의 저장소를 본다. */
  stops(): boolean {
    const saved = loadCharacter();
    const guest = saved?.account === null && saved.token !== this.agreed ? saved : null;
    this.submit.hidden = guest !== null;
    this.element.hidden = guest === null;
    if (guest) this.ask(guest);
    return guest !== null;
  }

  private ask(guest: SavedCharacter): void {
    const question = h('p', { id: 'title-ask' }, losingText(this.goAhead, guest.name));
    const stay = h('button', { className: 'button primary', type: 'button' }, `${guest.name} 이어하기`);
    stay.onclick = () => this.resume(guest);
    // 보내는 단추로 두면 입력칸에서 누른 Enter가 허락이 된다.
    const go = h('button', { className: 'button plain', type: 'button' }, this.goAhead);
    go.onclick = () => {
      this.agreed = guest.token;
      this.submit.form?.requestSubmit();
    };
    this.element.setAttribute('role', 'group');
    this.element.setAttribute('aria-labelledby', question.id);
    this.element.replaceChildren(question, h('div', { className: 'window-actions' }, stay, go));
    stay.focus();
  }
}
