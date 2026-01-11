import jobData from '@shared/data/jobs.json' with { type: 'json' };
import { type Guest, type ServerInfo, createGuest } from '../net/api';
import { Dir } from '../net/protocol';
import { type Sheet, playerName } from '../render/sheet';
import type { SavedCharacter } from '../saved-character';
import { h, setText } from './dom';

const MAX_NICKNAME = 8;
const PREVIEW_ZOOM = 3;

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
    const status = h('p', { className: 'title-status' });
    const error = h('p', { className: 'title-error', attrs: { role: 'alert' } });
    if (options.notice) error.textContent = options.notice;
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

    const showForm = (replacing: SavedCharacter | null) => {
      const form = createForm(options, error, replacing, finish);
      panel.replaceChildren(form.element);
      form.focus();
    };

    const { saved } = options;
    root.append(screen);
    if (saved) {
      const resume = h('button', { className: 'button primary', type: 'button' }, '이어하기');
      resume.onclick = () => finish(saved);
      const restart = h('button', { className: 'button quiet', type: 'button' }, '새로 시작');
      restart.onclick = () => {
        error.textContent = '';
        showForm(saved);
      };
      panel.append(
        h(
          'div',
          { className: 'resume' },
          preview(options.sheet, saved.job),
          h('div', {}, h('strong', {}, saved.name), h('span', {}, jobName(saved.job))),
        ),
        resume,
        restart,
        error,
      );
      resume.focus();
    } else {
      showForm(null);
    }

    options.info.then(
      ({ online, signups_open }) => {
        if (online > 0) setText(status, `지금 ${online.toLocaleString('ko-KR')}명이 접속해 있습니다`);
        if (!signups_open) setText(error, '지금은 새 캐릭터를 만들 수 없습니다.');
      },
      (reason: Error) => setText(error, reason.message),
    );
  });
}

function createForm(
  { sheet }: TitleOptions,
  error: HTMLElement,
  replacing: SavedCharacter | null,
  finish: (character: SavedCharacter) => void,
): { element: HTMLFormElement; focus(): void } {
  const nickname = h('input', {
    id: 'nickname',
    name: 'nickname',
    type: 'text',
    maxLength: MAX_NICKNAME,
    placeholder: '한글, 영문, 숫자 2~8자',
    required: true,
    autocomplete: 'off',
    spellcheck: false,
  });
  const jobs = jobData.jobs.map(({ id, name, desc }, index) =>
    h(
      'label',
      { className: 'job' },
      h('input', { type: 'radio', name: 'job', value: String(id), defaultChecked: index === 0 }),
      preview(sheet, id),
      h('span', { className: 'job-name' }, name),
      h('span', { className: 'job-desc' }, desc),
    ),
  );
  const start = h('button', { className: 'button primary', type: 'submit' }, '시작');
  const form = h(
    'form',
    { noValidate: true },
    h('label', { className: 'field-label', htmlFor: 'nickname' }, '닉네임'),
    nickname,
    h(
      'fieldset',
      { className: 'jobs' },
      h('legend', { className: 'field-label' }, '직업'),
      ...jobs,
    ),
    ...(replacing
      ? [h('p', { className: 'title-warning' }, `시작하면 ${replacing.name} 캐릭터로는 돌아갈 수 없습니다.`)]
      : []),
    start,
    error,
  );

  form.onsubmit = async (event) => {
    event.preventDefault();
    const name = nickname.value.trim();
    if (name === '') {
      setText(error, '닉네임을 입력해 주세요.');
      nickname.focus();
      return;
    }
    const job = Number(new FormData(form).get('job'));
    error.textContent = '';
    start.disabled = true;
    let guest: Guest;
    try {
      guest = await createGuest(name, job);
    } catch (reason) {
      setText(error, (reason as Error).message);
      start.disabled = false;
      nickname.focus();
      return;
    }
    finish({ token: guest.token, name: guest.name, job });
  };
  return { element: form, focus: () => nickname.focus() };
}

function jobName(id: number): string {
  return jobData.jobs.find((job) => job.id === id)?.name ?? '';
}

function preview(sheet: Sheet, job: number): HTMLCanvasElement {
  const { x, y, w, h: height } = sheet.frame(playerName(job, Dir.Down, 0));
  const canvas = h('canvas', {
    className: 'preview',
    width: w * PREVIEW_ZOOM,
    height: height * PREVIEW_ZOOM,
    attrs: { 'aria-hidden': 'true' },
  });
  const ctx = canvas.getContext('2d')!;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(sheet.canvas, x, y, w, height, 0, 0, canvas.width, canvas.height);
  return canvas;
}
