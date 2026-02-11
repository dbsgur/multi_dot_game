const STEPS: Readonly<Record<string, readonly [dx: number, dy: number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/**
 * 칸이 많은 묶음을 Tab 한 번으로 들어가 방향키로 고르게 한다.
 * 자판으로 들어왔을 때만 방향키를 가로챈다. 마우스로 누른 칸은 초점을 받지 않아 계속 걸을 수 있다.
 */
export function walkByArrows(container: HTMLElement, selector: string): void {
  const cells = () => [...container.querySelectorAll<HTMLElement>(selector)];
  container.addEventListener('focusin', ({ target }) => {
    const all = cells();
    if (all.includes(target as HTMLElement)) makeEntrance(all, target as HTMLElement);
  });
  container.addEventListener('keydown', (event) => {
    const step = STEPS[event.code];
    const from = event.target as HTMLElement;
    const all = cells();
    if (!step || !all.includes(from)) return;
    event.preventDefault();
    event.stopPropagation();
    neighbor(all, from, step)?.focus();
  });
  makeEntrance(cells(), null);
}

/** Tab으로 들어올 칸은 하나뿐이다. 고른 것이 있으면 그 칸이다. */
function makeEntrance(cells: HTMLElement[], entrance: HTMLElement | null): void {
  const chosen =
    entrance ?? cells.find((cell) => cell.getAttribute('aria-pressed') === 'true') ?? cells[0];
  for (const cell of cells) cell.tabIndex = cell === chosen ? 0 : -1;
}

function neighbor(
  cells: HTMLElement[],
  from: HTMLElement,
  [dx, dy]: readonly [number, number],
): HTMLElement | null {
  if (dy === 0) return cells[cells.indexOf(from) + dx] ?? null;
  const { offsetTop, offsetLeft } = from;
  const beyond = cells.filter((cell) => (cell.offsetTop - offsetTop) * dy > 0);
  if (beyond.length === 0) return null;
  const nearestRow = Math.min(...beyond.map((cell) => Math.abs(cell.offsetTop - offsetTop)));
  return beyond
    .filter((cell) => Math.abs(cell.offsetTop - offsetTop) === nearestRow)
    .reduce((best, cell) =>
      Math.abs(cell.offsetLeft - offsetLeft) < Math.abs(best.offsetLeft - offsetLeft) ? cell : best,
    );
}
