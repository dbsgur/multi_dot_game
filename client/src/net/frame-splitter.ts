const HEADER = 4;
const MAX_FRAME = 1 << 20;

/** WebTransport 스트림은 경계가 없어서 `u32` 길이를 보고 프레임을 잘라 낸다. */
export class FrameSplitter {
  private rest = new Uint8Array(0);

  push(chunk: Uint8Array): Uint8Array[] {
    let buf = chunk;
    if (this.rest.length > 0) {
      buf = new Uint8Array(this.rest.length + chunk.length);
      buf.set(this.rest);
      buf.set(chunk, this.rest.length);
    }
    const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    const frames: Uint8Array[] = [];
    let at = 0;
    while (buf.length - at >= HEADER) {
      const len = view.getUint32(at, true);
      if (len > MAX_FRAME) throw new RangeError(`frame too large: ${len}`);
      if (buf.length - at - HEADER < len) break;
      frames.push(buf.subarray(at + HEADER, at + HEADER + len));
      at += HEADER + len;
    }
    this.rest = buf.slice(at);
    return frames;
  }
}

export function withLength(frame: Uint8Array): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(HEADER + frame.length);
  new DataView(out.buffer).setUint32(0, frame.length, true);
  out.set(frame, HEADER);
  return out;
}
