export const WHITE = 0xffffff;

/** `from`에서 `to`로 `amount`(0~1)만큼 간 색. */
export function blend(from: number, to: number, amount: number): number {
  return eachChannel((shift) => {
    const [a, b] = [channel(from, shift), channel(to, shift)];
    return a + (b - a) * amount;
  });
}

/** 두 빛을 함께 받은 색. */
export function multiply(a: number, b: number): number {
  return eachChannel((shift) => (channel(a, shift) * channel(b, shift)) / 0xff);
}

function channel(color: number, shift: number): number {
  return (color >> shift) & 0xff;
}

function eachChannel(value: (shift: number) => number): number {
  return [16, 8, 0].reduce((color, shift) => color | (Math.round(value(shift)) << shift), 0);
}
