import type { ConnectionState } from '../net/connection';
import { h } from './dom';

interface Actions {
  reconnect(): void;
  leave(): void;
}

export class ConnectionOverlay {
  private readonly element: HTMLElement;
  private readonly message = h('p');
  private readonly buttons = h('div', { className: 'overlay-buttons' });

  constructor(
    root: HTMLElement,
    private readonly actions: Actions,
  ) {
    this.element = h(
      'div',
      { className: 'overlay', attrs: { role: 'status' } },
      h('div', { className: 'panel' }, this.message, this.buttons),
    );
    root.append(this.element);
  }

  show(state: ConnectionState): void {
    this.element.hidden = state.phase === 'online';
    if (state.phase === 'ended') {
      this.render(state.text, this.buttonFor(state.reason));
    } else if (state.phase === 'waiting') {
      const reason = state.text === null ? '연결이 끊겨' : `${state.text} 저절로`;
      this.render(`${reason} 다시 접속하고 있습니다. (${state.attempt}번째 시도)`);
    } else if (this.message.textContent === '') {
      this.render('접속하고 있습니다.');
    }
    if (state.phase === 'online') this.message.textContent = '';
  }

  destroy(): void {
    this.element.remove();
  }

  private render(text: string, button?: HTMLButtonElement): void {
    this.message.textContent = text;
    this.buttons.replaceChildren(...(button ? [button] : []));
    button?.focus();
  }

  private buttonFor(reason: Extract<ConnectionState, { phase: 'ended' }>['reason']) {
    const button = h('button', { className: 'button primary', type: 'button' });
    if (reason === 'outdated') {
      button.textContent = '새로고침';
      button.onclick = () => location.reload();
    } else if (reason === 'replaced' || reason === 'kicked') {
      button.textContent = '여기서 다시 접속';
      button.onclick = () => {
        // 단추를 치워 거듭 눌러 되풀이 접속하지 않게 한다.
        this.message.textContent = '';
        this.actions.reconnect();
      };
    } else {
      button.textContent = '처음 화면으로';
      button.onclick = () => this.actions.leave();
    }
    return button;
  }
}
