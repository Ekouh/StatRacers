// Drawing tools shared by both cards. Everything is in card units; the canvas is already scaled.
import { black, css, faint, grey, level, mix, shade, white } from "../core/colour.js";

const FALLBACK = 'Bahnschrift, "Segoe UI", "Yu Gothic UI", "Malgun Gothic", "Microsoft YaHei UI", sans-serif';
export const LEFT = 0, CENTRE = 0.5, RIGHT = 1;
const NONE = [0, 0, 0, 0];

/**
 * Sheets drawn ahead (icons, borders, backgrounds) lie on the graphics card. When it has a fault they are all empty,
 * and cards would be drawn without them. `broken` tells whether that has happened; `then` is called at once when it does.
 */
export class Graphics {
  constructor(then) {
    const sheet = newCanvas(1, 1);
    this.gl = sheet.getContext("webgl");
    sheet.addEventListener("webglcontextlost", then);
  }
  get broken() { return !!this.gl?.isContextLost(); }
}

export const newCanvas = (w, h) => Object.assign(document.createElement("canvas"), { width: Math.max(1, Math.round(w)), height: Math.max(1, Math.round(h)) });

/** Bitmaps that are made once and used again until their key changes. */
export class Cache {
  constructor(limit) { this.limit = limit; this.map = new Map(); }
  get(key, make) {
    if (!this.map.has(key)) {
      if (this.map.size >= this.limit) this.map.delete(this.map.keys().next().value);
      this.map.set(key, make());
    }
    return this.map.get(key);
  }
}

const quads = new Cache(24), tints = new Cache(160), metrics = new Map();

/** Largest size up to `size` at which `width(size)` fits into `max`. Measured, because letter spacing does not shrink with the text. */
export function fitSize(size, max, width) {
  const w = width(size);
  if (w <= max) return size;
  let s = (size * max) / w;
  for (let i = 0; i < 24 && width(s) > max; i++) s *= 0.965;
  return s;
}

export class Pen {
  /** `gap` is the space between letters in card units. */
  constructor(ctx, italic, gap) {
    this.c = ctx;
    this.style = italic ? "italic" : "normal";
    this.gap = gap;
    ctx.letterSpacing = `${gap}px`;
    ctx.textBaseline = "alphabetic";
    ctx.textAlign = "left";
    ctx.lineJoin = "round";
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    let m = metrics.get(this.style);
    if (!m) {
      ctx.font = this.font(200);
      const h = ctx.measureText("H");
      m = { cap: h.actualBoundingBoxAscent / 200, rise: h.fontBoundingBoxAscent / 200, sink: h.fontBoundingBoxDescent / 200 };
      metrics.set(this.style, m);
    }
    Object.assign(this, m);
  }

  font(size) { return `${this.style} ${size}px "Pro Racing", ${FALLBACK}`; }

  // ---- shapes

  trace(points) {
    const { c } = this;
    c.beginPath();
    points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.closePath();
  }

  fill(points, colour) { this.trace(points); this.c.fillStyle = css(colour); this.c.fill(); }

  outline(points, colour, width) { this.trace(points); this.stroke(colour, width); }

  stroke(colour, width) { this.c.strokeStyle = css(colour); this.c.lineWidth = width; this.c.stroke(); }

  line(x1, y1, x2, y2, colour, width) { const { c } = this; c.beginPath(); c.moveTo(x1, y1); c.lineTo(x2, y2); this.stroke(colour, width); }

  rect(x, y, w, h, colour, radius = 0) {
    const { c } = this;
    c.fillStyle = css(colour);
    if (!radius) return c.fillRect(x, y, w, h);
    c.beginPath(); c.roundRect(x, y, w, h, radius); c.fill();
  }

  /** Colours along a line from (x1, y1) to (x2, y2): [[position, colour], ...] */
  along(x1, y1, x2, y2, stops) {
    const g = this.c.createLinearGradient(x1, y1, x2, y2);
    for (const [at, colour] of stops) g.addColorStop(Math.min(1, Math.max(0, at)), css(colour));
    return g;
  }

  down(x, y, w, h, stops) { this.c.fillStyle = this.along(0, y, 0, y + h, stops); this.c.fillRect(x, y, w, h); }
  across(x, y, w, h, stops) { this.c.fillStyle = this.along(x, 0, x + w, 0, stops); this.c.fillRect(x, y, w, h); }

  /** Rectangle with a colour in each corner: top left, top right, bottom right, bottom left. */
  corners(x, y, w, h, colours) {
    const picture = quads.get(colours.map(css).join(), () => {
      const n = 32, sheet = newCanvas(n, n), ctx = sheet.getContext("2d"), data = ctx.createImageData(n, n);
      const [a, b, d, e] = colours;
      for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
        const [r, g, u, o] = mix(mix(a, b, i / (n - 1)), mix(e, d, i / (n - 1)), j / (n - 1));
        data.data.set([r, g, u, o * 255], (j * n + i) * 4);
      }
      ctx.putImageData(data, 0, 0);
      return sheet;
    });
    this.c.drawImage(picture, 0.5, 0.5, 31, 31, x, y, w, h);
  }

  /** Convex shape lit from the top left. */
  lit(points, colour) {
    const xs = points.map((p) => p[0]), ys = points.map((p) => p[1]);
    const left = Math.min(...xs), top = Math.min(...ys), w = Math.max(1, Math.max(...xs) - left), h = Math.max(1, Math.max(...ys) - top);
    const [hi, lo] = colour[0] + colour[1] + colour[2] > 120 ? [shade(colour, 0.26), shade(colour, -0.36)] : [shade(colour, 0.13), shade(colour, -0.55)];
    const [gx, gy] = [0.25 / w, 0.75 / h], d = gx * gx + gy * gy;
    this.trace(points);
    this.c.fillStyle = this.along(left, top, left + gx / d, top + gy / d, [[0, hi], [1, lo]]);
    this.c.fill();
  }

  /** Soft round light. */
  glow(x, y, r, colour) {
    const { c } = this, g = c.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, css(colour)); g.addColorStop(1, css(faint(colour, 0)));
    c.fillStyle = g; c.fillRect(x - r, y - r, 2 * r, 2 * r);
  }

  /** Light spilling inwards from all four edges. */
  rim(x, y, w, h, deep, colour) {
    const off = faint(colour, 0);
    this.down(x, y, w, deep, [[0, colour], [1, off]]);
    this.down(x, y + h - deep, w, deep, [[0, off], [1, colour]]);
    this.across(x, y, deep, h, [[0, colour], [1, off]]);
    this.across(x + w - deep, y, deep, h, [[0, off], [1, colour]]);
  }

  /** A line that looks cut into the panel and fades out at both ends. */
  groove(x, y, w) {
    for (const [dy, colour] of [[0, black(230)], [1.4, white(62)]]) this.across(x, y + dy, w, 1.4, [[0, faint(colour, 0)], [0.12, colour], [0.62, colour], [1, faint(colour, 0)]]);
  }

  /** Statistic bar in ten raised increments: red at 0, yellow at 10, green at 20. `v` is 0 to 1. */
  bar(x, y, w, h, v) {
    const colour = level(v);
    this.rect(x - 2, y - 2, w + 4, h + 4, black(215), 3);
    if (v > 0) for (const [d, a] of [[6, 0.06], [3, 0.12]]) this.rect(x - d, y - d, w * v + 2 * d, h + 2 * d, faint(colour, a), d);
    const step = w / 10;
    for (let n = 0; n < 10; n++) {
      const left = x + step * n + 0.9, wide = step - 1.8;
      // empty increment: a recess, darkest under its top lip
      this.down(left, y, wide, h, [[0, grey(17)], [1, grey(47)]]);
      const part = Math.min(1, Math.max(0, v * 10 - n)) * wide;
      if (part <= 0) continue;
      // rounded body: brightest a third of the way down, falling away to a shadowed foot
      this.down(left, y, part, h, [[0, shade(colour, 0.12)], [0.32, shade(colour, 0.3)], [0.68, shade(colour, -0.1)], [1, shade(colour, -0.5)]]);
      this.rect(left, y, part, 1.3, shade(colour, 0.5));
      const side = Math.min(5, part * 0.22);
      this.across(left, y, side, h, [[0, white(34)], [1, white(0)]]);
      this.across(left + part - side, y, side, h, [[0, black(0)], [1, black(70)]]);
    }
    // soft shadow cast into the slot from above
    this.down(x, y, w, h * 0.16, [[0, black(80)], [1, black(0)]]);
  }

  // ---- pictures

  /** A symbol recoloured from top to bottom. */
  tinted(picture, top, low) {
    return tints.get(`${picture.src}|${css(top)}|${css(low)}`, () => {
      const sheet = newCanvas(picture.width, picture.height), c = sheet.getContext("2d");
      const g = c.createLinearGradient(0, 0, 0, sheet.height);
      g.addColorStop(0, css(top)); g.addColorStop(1, css(low));
      c.fillStyle = g; c.fillRect(0, 0, sheet.width, sheet.height);
      // white takes the colour, dark details stay dark, the outline is the picture's own
      c.globalCompositeOperation = "multiply"; c.drawImage(picture, 0, 0);
      c.globalCompositeOperation = "destination-in"; c.drawImage(picture, 0, 0);
      return sheet;
    });
  }

  /** Trait badge: a shield in the driver's colour. Statistic badge: a dark steel octagon with a coloured rim. */
  badge(picture, x, y, r, main, stat) {
    const shape = stat ? [[-0.42, -1], [0.42, -1], [1, -0.42], [1, 0.42], [0.42, 1], [-0.42, 1], [-1, 0.42], [-1, -0.42]]
      : [[-0.8, -1], [0.8, -1], [1, -0.75], [1, 0.35], [0.55, 0.85], [0, 1.1], [-0.55, 0.85], [-1, 0.35], [-1, -0.75]];
    const at = (s, d) => shape.map(([a, b]) => [x + a * s * r, y + (b * s + d) * r]);
    this.fill(at(1.12, 0.12), black(130));
    this.lit(at(1.08, 0), stat ? main : shade(main, 0.2));
    this.lit(at(0.94, 0), stat ? grey(44) : shade(main, -0.55));
    if (!picture) return;
    const [hi, lo] = stat ? [shade(main, 0.75), shade(main, 0.15)] : [white(255), shade(main, 0.62)];
    const s = r * (stat ? 1.36 : 1.56), left = x - s / 2, top = y - s / 2;
    this.c.drawImage(this.tinted(picture, black(170), black(170)), left + 0.04 * s, top + 0.07 * s, s, s);
    this.c.drawImage(this.tinted(picture, hi, lo), left, top, s, s);
  }

  // ---- lettering

  width(s, size) { this.c.font = this.font(size); return this.c.measureText(s).width; }
  fit(s, size, max) { return fitSize(size, max, (z) => this.width(s, z)); }

  /** Places a line so that its capitals are centred on y. */
  print(s, x, y, side, size, style) {
    const { c } = this;
    c.font = this.font(size);
    c.fillStyle = Array.isArray(style) ? css(style) : style;
    c.fillText(s, side ? x - c.measureText(s).width * side : x, y + (this.cap * size) / 2);
  }

  /** Shaded from top to bottom like polished metal. */
  metal(y, size, top, low = shade(top, -0.34)) {
    const first = y + (this.cap / 2 - this.rise) * size, h = (this.rise + this.sink) * size;
    return this.along(0, first + 0.2 * h, 0, first + 0.8 * h, [[0, top], [1, low]]);
  }

  /** Paragraphs with open line spacing: [{ text, y }] and the height of everything. */
  lines(s, size, width, gap) {
    this.c.font = this.font(size);
    const step = size * gap, out = [];
    let y = 0;
    const paragraphs = s.split("\n");
    paragraphs.forEach((text, n) => {
      let line = "";
      const push = (t) => { out.push({ text: t, y }); y += step; };
      for (const word of text.split(/(?<=\s)/)) {
        if (line && this.c.measureText((line + word).trimEnd()).width > width) { push(line.trimEnd()); line = ""; }
        line += word;
        // a word longer than the line is cut
        while (line.length > 1 && this.c.measureText(line.trimEnd()).width > width) {
          let k = line.length - 1;
          while (k > 1 && this.c.measureText(line.slice(0, k)).width > width) k--;
          push(line.slice(0, k)); line = line.slice(k);
        }
      }
      push(line.trimEnd());
      // a gap after each paragraph; an empty line adds about half a line more, not a whole one
      if (n < paragraphs.length - 1) y += text ? step * 0.35 : -step * 0.5;
    });
    return { lines: out, height: y };
  }

  /** Largest size, in half steps, at which a text fills but never leaves its box or splits a word. */
  bestSize(s, w, h, gap, max) {
    const words = s.split(/\s+/);
    const fits = (z) => words.every((t) => this.width(t, z) <= w) && this.lines(s, z, w, gap).height <= h;
    let lo = 12, hi = max * 2;
    while (lo < hi) { const mid = Math.ceil((lo + hi) / 2); if (fits(mid / 2)) lo = mid; else hi = mid - 1; }
    return lo / 2;
  }

  /**
   * Text and size for a box. Where many short lines would need letters below `least`, the lines run on instead,
   * so the text stays readable and never leaves its box.
   */
  settle(s, w, h, gap, max, least) {
    const size = this.bestSize(s, w, h, gap, max);
    if (size >= least && this.lines(s, size, w, gap).height <= h) return [s, size];
    const joined = s.replace(/\s*\n\s*/g, " ").trim();
    return [joined, this.bestSize(joined, w, h, gap, max)];
  }

  /** Writes a paragraph; `size` shrinks until it fits. */
  paragraph(s, x, y, w, h, size, gap, centred, shadows) {
    let set = this.lines(s, size, w, gap);
    while (set.height > h && size > 6) { size -= 0.5; set = this.lines(s, size, w, gap); }
    const top = centred ? y + (h - set.height) / 2 : y;
    for (const { text, y: dy } of set.lines) {
      if (!text) continue;
      const middle = top + dy + (this.rise - this.cap / 2) * size;
      const [px, side] = centred ? [x + w / 2, CENTRE] : [x, LEFT];
      for (const d of shadows) this.print(text, px + d * 0.8, middle + d, side, size, black(150));
      this.print(text, px, middle, side, size, this.metal(middle, size, white(255), shade(white(255), -0.3)));
    }
  }
}

/** The part of a picture that fills w x h without stretching: source x, y, width, height. */
export function cover(picture, w, h) {
  const k = Math.max(w / picture.width, h / picture.height), sw = w / k, sh = h / k;
  return [(picture.width - sw) / 2, (picture.height - sh) / 2, sw, sh];
}

/** A broad, slanted band of light across the card, half as strong at the bottom. */
let sheen;
function band() {
  if (sheen) return sheen;
  const n = 256, steps = [[-0.05, 0], [0.2, 3], [0.45, 8], [0.7, 3], [0.95, 0]], light = (v) => white(v)[3] * 255;
  sheen = newCanvas(n, n);
  const c = sheen.getContext("2d"), image = c.createImageData(n, n), hold = (v) => Math.min(1, Math.max(0, v));
  for (let j = 0; j < n; j++) {
    const y = j / (n - 1), at = steps.map(([x, v]) => [hold(x + 0.2) * (1 - y) + hold(x - 0.1) * y, light(v) * (1 - y) + light(v >> 1) * y]);
    for (let i = 0; i < n; i++) {
      const x = i / (n - 1), k = at.findIndex((s) => s[0] > x);
      const [a, b] = [at[k - 1], at[k]];
      image.data.set([255, 255, 255, k > 0 ? a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]) : 0], (j * n + i) * 4);
    }
  }
  c.putImageData(image, 0, 0);
  return sheen;
}

/** Diagonal sheen, light in the glow colour, and darkened lower corners. `at` is where the light stands, in shares of the card. `open` keeps the bottom right lighter. */
export function cardLight(pen, w, h, accent, g, at, open, edges) {
  if (edges) pen.rim(0, 0, w, h, w * 0.07, faint(accent, 0.3 * g));
  pen.c.globalCompositeOperation = "lighter"; pen.c.drawImage(band(), 0, 0, w, h); pen.c.globalCompositeOperation = "source-over";
  pen.glow(0.95 * w, 0.12 * h, w * 0.55, faint(shade(accent, 0.25), 0.16 * g));
  pen.glow(at[0] * w, at[1] * h, w * 0.42, faint(accent, 0.4 * g));
  pen.corners(0, 0.8 * h, w, 0.2 * h, [NONE, NONE, black(open ? 30 : 90), black(150)]);
}
