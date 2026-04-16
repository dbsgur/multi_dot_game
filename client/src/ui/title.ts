import type { ServerInfo } from '../net/api';
import { DEFAULT_LOOK } from '../game/look';
import type { Sheet } from '../render/sheet';
import { type SavedCharacter, saveCharacter } from '../saved-character';
import { h, setText } from './dom';
import { starterGear } from '../game/worn';
import { drawPerson } from './person-icon';
import { type CameBack, type TitleScreen, firstScreen } from './title-first';
import { losingText } from './title-guest';
import { loginForm } from './title-login';
import { type TitleHost, type TitlePart, startForm } from './title-start';
import { isTouchOnly, touchNotice } from './title-touch';

const CLOSED_TEXT = '지금은 새 캐릭터를 만들 수 없습니다. 로그인은 할 수 있습니다.';

interface TitleOptions {
  sheet: Sheet;
  saved: SavedCharacter | null;
  info: Promise<ServerInfo>;
  cameBack: CameBack;
}

/** 시작할 캐릭터가 정해지면 화면을 치우고 돌려준다. */
export function showTitle(root: HTMLElement, options: TitleOptions): Promise<SavedCharacter> {
  return new Promise((resolve) => {
    const { sheet, saved, info, cameBack: { notice, loginAs } } = options;
    const status = h('p', { className: 'title-status' });
    const reason = h('p', { className: 'title-error', attrs: { role: 'alert' } }, notice ?? '');
    const closed = h('p', { className: 'title-closed', hidden: true, attrs: { role: 'status' } }, CLOSED_TEXT);
    const error = h('p', { className: 'title-error', attrs: { role: 'alert' } });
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

    let touchOnly = isTouchOnly();
    let signupsOpen = true;
    /** 저절로 고른 화면. 유저가 스스로 옮겨 갔으면 null이고, 그 뒤로는 바꾸지 않는다. */
    let first: TitleScreen | null = null;

    const show = ({ element, focus }: TitlePart, goAhead: string) => {
      panel.replaceChildren(reason, closed, ...(saved ? [leavingNote(saved, goAhead)] : []), element);
      focus();
    };
    const go = (screen: TitleScreen) => () => {
      first = null;
      setText(reason, '');
      setText(error, '');
      screens[screen]();
    };
    const host = (link: Link): TitleHost => ({
      error,
      links: linkRow([link, ...(saved ? [[`${saved.name} 이어하기`, go('resume')] as const] : [])]),
      enter: finishNew,
      resume: finish,
    });
    const screens: Record<TitleScreen, () => void> = {
      start: () => show(startForm(sheet, host(['이미 아이디가 있어요', go('login')])), '새로 시작'),
      login: () => show(loginForm(host(['처음이에요', go('start')]), loginAs ?? ''), '로그인'),
      resume: () => {
        const resume = h('button', { className: 'button primary', type: 'button' }, '이어하기');
        resume.onclick = () => finish(saved!);
        panel.replaceChildren(
          reason,
          card(saved!),
          error,
          resume,
          linkRow([['다른 아이디로 로그인', go('login')], ['새로 시작', go('start')]]),
        );
        resume.focus();
      },
      touch: () => {
        const proceed = () => {
          touchOnly = false;
          showFirst();
        };
        panel.replaceChildren(reason, touchNotice(proceed));
      },
    };
    const showFirst = () => {
      const next = firstScreen({ saved, loginAs, touchOnly, signupsOpen });
      if (next === first) return;
      first = next;
      screens[next]();
    };

    root.append(screen);
    showFirst();
    info.then(
      ({ online, signups_open }) => {
        if (online > 0) setText(status, `지금 ${online.toLocaleString('ko-KR')}명이 접속해 있습니다`);
        signupsOpen = signups_open;
        closed.hidden = signups_open;
        if (first !== null) showFirst();
      },
      (failed: Error) => setText(error, failed.message),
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

function card({ name, weapon, look, worn, account }: SavedCharacter): HTMLElement {
  return h(
    'div',
    { className: 'resume' },
    // 모습이나 낀 것을 아직 모르면 기본 모습에 처음 받는 무기로 그린다. 들어가면 서버가 알려 준다.
    ...(weapon === null ? [] : [drawPerson(look ?? DEFAULT_LOOK, worn ?? starterGear(weapon), 3, 'preview')]),
    h(
      'div',
      {},
      h('strong', {}, name),
      h('span', {}, account === null ? '게스트. 이 브라우저에서만 이어집니다' : `아이디 ${account}`),
    ),
  );
}

/** 다른 캐릭터로 들어가면 지금 저장된 토큰을 잃는다. */
function leavingNote({ name, account }: SavedCharacter, goAhead: string): HTMLElement {
  return account === null
    ? h(
        'p',
        { className: 'title-note bad' },
        `${losingText(goAhead, name)} 아끼는 캐릭터면 이어하기로 들어가 먼저 가입하세요.`,
      )
    : h('p', { className: 'title-note' }, `${name} 캐릭터는 아이디 ${account}로 다시 로그인하면 이어집니다.`);
}
