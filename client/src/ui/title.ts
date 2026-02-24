import type { ServerInfo } from '../net/api';
import { Dir } from '../net/protocol';
import { type Sheet, playerName } from '../render/sheet';
import { type SavedCharacter, saveCharacter } from '../saved-character';
import { h, setText } from './dom';
import { drawIcon } from './icon';
import { loginForm } from './title-login';
import { type TitlePart, startForm } from './title-start';
import { isTouchOnly, touchNotice } from './title-touch';

interface TitleOptions {
  sheet: Sheet;
  saved: SavedCharacter | null;
  info: Promise<ServerInfo>;
  /** 게임에서 돌아온 이유. */
  notice: string | null;
}

/** 시작할 캐릭터가 정해지면 화면을 치우고 돌려준다. */
export function showTitle(root: HTMLElement, options: TitleOptions): Promise<SavedCharacter> {
  return new Promise((resolve) => {
    const { sheet, saved, info, notice } = options;
    const status = h('p', { className: 'title-status' });
    const error = h('p', { className: 'title-error', attrs: { role: 'alert' } }, notice ?? '');
    const panel = h('div', { className: 'title-panel' });
    const screen = h(
      'main',
      { className: 'title' },
      h('h1', {}, '도트 육성 RPG'),
      h('p', { className: 'title-lead' }, '모두가 한 맵에서 함께 걷고, 이야기하고, 사냥합니다.'),
      panel,
      status,
    );
    const finish = (character: SavedCharacter) => {
      screen.remove();
      resolve(character);
    };
    // 이어할 때는 저장하지 않는다. 그사이 다른 탭에서 만든 캐릭터를 덮어쓴다.
    const finishNew = (character: SavedCharacter) => {
      saveCharacter(character);
      finish(character);
    };
    const say = (message: string) => setText(error, message);

    const show = ({ element, focus }: TitlePart, ...links: Link[]) => {
      panel.replaceChildren(
        ...(saved ? [leavingNote(saved)] : []),
        element,
        linkRow(links),
      );
      focus();
    };
    const back: Link[] = saved ? [[`${saved.name} 이어하기`, () => showResume(saved)]] : [];
    const showStart = () =>
      show(startForm(sheet, error, finishNew, finish), ['이미 아이디가 있어요', () => clear(showLogin)], ...back);
    const showLogin = () =>
      show(loginForm(error, finishNew, finish), ['처음이에요', () => clear(showStart)], ...back);
    const showResume = (character: SavedCharacter) => {
      const resume = h('button', { className: 'button primary', type: 'button' }, '이어하기');
      resume.onclick = () => finish(character);
      panel.replaceChildren(
        card(sheet, character),
        error,
        resume,
        linkRow([
          ['다른 아이디로 로그인', () => clear(showLogin)],
          ['새로 시작', () => clear(showStart)],
        ]),
      );
      resume.focus();
    };
    const clear = (next: () => void) => {
      say('');
      next();
    };

    root.append(screen);
    if (saved) showResume(saved);
    else if (isTouchOnly()) panel.replaceChildren(touchNotice(showStart));
    else showStart();

    info.then(
      ({ online, signups_open }) => {
        if (online > 0) setText(status, `지금 ${online.toLocaleString('ko-KR')}명이 접속해 있습니다`);
        if (!signups_open) say('지금은 새 캐릭터를 만들 수 없습니다. 로그인은 할 수 있습니다.');
      },
      (reason: Error) => say(reason.message),
    );
  });
}

type Link = readonly [text: string, run: () => void];

function linkRow(links: readonly Link[]): HTMLElement {
  return h(
    'div',
    { className: 'title-links' },
    ...links.map(([text, run]) => {
      const button = h('button', { className: 'button quiet', type: 'button' }, text);
      button.onclick = run;
      return button;
    }),
  );
}

function card(sheet: Sheet, { name, weapon, account }: SavedCharacter): HTMLElement {
  return h(
    'div',
    { className: 'resume' },
    ...(weapon === null ? [] : [drawIcon(sheet, playerName(weapon, Dir.Down, 0), 3, 'preview')]),
    h(
      'div',
      {},
      h('strong', {}, name),
      h('span', {}, account === null ? '게스트. 이 브라우저에서만 이어집니다' : `아이디 ${account}`),
    ),
  );
}

/** 다른 캐릭터로 들어가면 지금 저장된 토큰을 잃는다. */
function leavingNote({ name, account }: SavedCharacter): HTMLElement {
  return account === null
    ? h(
        'p',
        { className: 'title-note bad' },
        `게스트 ${name} 캐릭터로는 다시 돌아올 수 없습니다. 아끼는 캐릭터면 이어하기로 들어가 먼저 가입하세요.`,
      )
    : h('p', { className: 'title-note' }, `${name} 캐릭터는 아이디 ${account}로 다시 로그인하면 이어집니다.`);
}
