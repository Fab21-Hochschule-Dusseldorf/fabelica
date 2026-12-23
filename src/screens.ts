// The pictures of the displays at an MCU block's pins (fabelica#16): a run's bytes for a part
// (`mo_displays`, the chip's bridge's), the first its kind, drawn as an image over its icon's screen.
import type { MoShape } from "./types";

// (each kind's screen, the rectangle of its icon filled in this colour, and its drawing)
const KINDS: Record<number, { fill: [number, number, number]; draw: (b: number[]) => HTMLCanvasElement }> = {
  // (an OLED of 128 x 64: on, then 64 rows of 16 bytes, the leftmost pixel in the top bit)
  1: { fill: [5, 7, 10], draw: (b) => paint(128, 64, (g) => {
    g.fillStyle = "#05070a";
    g.fillRect(0, 0, 128, 64);
    g.fillStyle = "#d6ecff";
    for (let y = 0; y < 64 && b[1]; y++) for (let x = 0; x < 128; x++) if ((b[2 + y * 16 + (x >> 3)] >> (7 - (x & 7))) & 1) g.fillRect(x, y, 1, 1);
  }) },
  // (an LCD of 16 x 2 characters: its flags (1 the backlight, 2 on), 32 characters, 8 of its own of 8 rows)
  2: { fill: [86, 101, 44], draw: (b) => paint(16 * 12 + 8, 2 * 18 + 8, (g) => {
    g.fillStyle = b[1] & 1 ? "#9fce3e" : "#56652c";
    g.fillRect(0, 0, 16 * 12 + 8, 44);
    if (!(b[1] & 2)) return;
    g.fillStyle = "#1c2a12";
    g.font = "bold 15px ui-monospace, Menlo, monospace";
    g.textBaseline = "middle";
    g.textAlign = "center";
    for (let k = 0; k < 32; k++) {
      const c = b[2 + k], x = 4 + (k % 16) * 12, y = 4 + Math.floor(k / 16) * 18;
      // (its own characters, 0 to 15: its CGRAM's 5 x 8 pixels, two by two)
      if (c < 16) for (let r = 0; r < 8; r++) for (let p = 0; p < 5; p++) (b[34 + (c & 7) * 8 + r] >> (4 - p)) & 1 && g.fillRect(x + 1 + 2 * p, y + 1 + 2 * r, 2, 2);
      else g.fillText(c === 0x5c ? "¥" : c === 0x7e ? "→" : c === 0x7f ? "←" : c === 0xdf ? "°" : c < 0x80 ? String.fromCharCode(c) : "▯", x + 6, y + 9);
    }
  }) },
  // (a strip of LEDs: their count, then red, green and blue of each)
  // (each LED a dot in its share of the strip: the canvas of the screen's proportions)
  3: { fill: [28, 28, 30], draw: (b) => paint(300, 40, (g) => {
    const step = 300 / Math.max(1, b[1]);
    for (let k = 0; k < b[1]; k++) {
      g.fillStyle = `rgb(${b[2 + 3 * k]}, ${b[3 + 3 * k]}, ${b[4 + 3 * k]})`;
      g.beginPath();
      g.arc(step * (k + 0.5), 20, Math.min(16, step * 0.4), 0, 2 * Math.PI);
      g.fill();
    }
  }) },
};

function paint(w: number, h: number, draw: (g: CanvasRenderingContext2D) => void) {
  const c = document.createElement("canvas");
  (c.width = w), (c.height = h);
  draw(c.getContext("2d")!);
  return c;
}

// (the pictures drawn last, by their bytes: a run paused or a cursor moved back draws none again)
const drawn = new Map<string, string>();

/** A display's picture as a shape of its icon (`shapes`, its class's): an image over its screen; none
 *  where the bytes are none, or the icon has no screen of that kind. */
export function screenShape(bytes: number[] | undefined, shapes: MoShape[] | undefined): MoShape | null {
  const kind = bytes && KINDS[bytes[0]], screen = kind && shapes?.find((m) => m.k === "rect" && m.fill?.every((v, k) => v === kind.fill[k]));
  if (!kind || !screen) return null;
  const key = bytes.join();
  let src = drawn.get(key);
  if (!src) {
    src = kind.draw(bytes).toDataURL();
    if (drawn.size > 64) drawn.delete(drawn.keys().next().value!);
    drawn.set(key, src);
  }
  return { k: "image", p: screen.p, w: 0, src };
}
