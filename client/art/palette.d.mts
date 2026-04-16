/** 팔레트 번호 → [r, g, b, a](0~255). 0번은 투명이다. */
export const RGBA: readonly (readonly [number, number, number, number])[];
export const PALETTE: Readonly<Record<string, string>>;
export function colorIndex(name: string): number;
