import mapUrl from '@shared/map.bin?url';
import { exposeDebug } from './debug';
import { Game } from './game';
import { type WorldMap, loadMap } from './game/map';
import { fetchInfo } from './net/api';
import { type TransportPreference, createDialer } from './net/transport';
import { type Sheet, loadSheet } from './render/sheet';
import type { Scene } from './render/scene';
import { type SavedCharacter, loadCharacter, saveCharacter } from './saved-character';
import { h } from './ui/dom';
import { showTitle } from './ui/title';

const FONT_WAIT_MS = 3000;
const TOWN_CENTER = { x: 128, y: 128 };

const params = new URLSearchParams(location.search);
const ui = document.querySelector<HTMLElement>('#ui')!;
const canvas = document.querySelector<HTMLCanvasElement>('#view')!;

async function main(): Promise<void> {
  const sheetReady = loadSheet(import.meta.env.BASE_URL);
  const mapReady = loadMap(mapUrl);
  // Pixi는 크기가 커서 처음 화면을 먼저 보여 주고 뒤에서 받는다.
  const sceneReady = Promise.all([import('./render/scene'), mapReady, sheetReady, fontReady()]).then(
    ([{ Scene }, map, sheet]) => Scene.create(canvas, map, sheet),
  );
  sceneReady.catch(() => {});

  let game: Game | null = null;
  if (import.meta.env.DEV || params.has('debug')) exposeDebug(() => game);
  void sceneReady.then((scene) => startLoop(scene, () => game)).catch(() => {});

  const dial = createDialer(preferredTransport());
  let notice: string | null = null;
  for (;;) {
    const saved = loadCharacter();
    const character = await showTitle(ui, {
      sheet: await sheetReady,
      saved,
      info: fetchInfo(),
      notice,
    });
    // 이어할 때도 저장하면 그사이 다른 탭에서 만든 캐릭터를 덮어쓴다.
    if (character !== saved) saveCharacter(character);
    game = await enter(character, sceneReady, await mapReady, await sheetReady);
    notice = await game.finished;
    game = null;
  }

  async function enter(character: SavedCharacter, ready: Promise<Scene>, map: WorldMap, sheet: Sheet) {
    const loading = h('p', { className: 'loading', attrs: { role: 'status' } }, '불러오고 있습니다.');
    ui.append(loading);
    const scene = await ready;
    loading.remove();
    return new Game({ root: ui, map, sheet, scene, dial, character });
  }
}

function startLoop(scene: Scene, current: () => Game | null): void {
  const loop = (now: number) => {
    const game = current();
    if (game) game.frame(now);
    else scene.draw(TOWN_CENTER, null, null, now);
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

/** 이름표는 글꼴을 받은 뒤에 구워야 한다. 글꼴을 못 받아도 게임은 되어야 한다. */
async function fontReady(): Promise<void> {
  const timeout = new Promise((resolve) => setTimeout(resolve, FONT_WAIT_MS));
  await Promise.race([document.fonts.load('12px Galmuri11', '가'), timeout]).catch(() => {});
}

function preferredTransport(): TransportPreference {
  const wanted = params.get('transport');
  if (wanted === 'ws') return 'websocket';
  if (wanted === 'wt') return 'webtransport';
  return 'auto';
}

main().catch((error: unknown) => {
  console.error(error);
  ui.replaceChildren(
    h(
      'div',
      { className: 'overlay', attrs: { role: 'alert' } },
      h(
        'div',
        { className: 'panel' },
        h('p', {}, '게임을 불러오지 못했습니다. 새로고침해도 같으면 다른 브라우저로 열어 주세요.'),
      ),
    ),
  );
});
