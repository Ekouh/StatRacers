// Colours as [red, green, blue, alpha], 0 to 255 and 0 to 1.

const GREY = [160, 160, 160, 1];

/** Reads "#RGB", "#RRGGBB" (with or without #). Transparency is ignored. Null when it is not a colour. */
export function parse(text) {
  const h = String(text ?? "").trim().replace(/^#/, "");
  if (!/^[0-9a-f]+$/i.test(h)) return null;
  if (h.length === 3 || h.length === 4) return [0, 1, 2].map((i) => parseInt(h[i] + h[i], 16)).concat(1);
  if (h.length === 6 || h.length === 8) return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(1);
  return null;
}

/** Like parse, but anything unusable becomes grey, as it always has on the cards. */
export const colour = (text) => parse(text) ?? GREY;

export const hex = (c) => "#" + c.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join("").toUpperCase();

export const css = ([r, g, b, a = 1]) => `rgba(${r.toFixed(1)},${g.toFixed(1)},${b.toFixed(1)},${a.toFixed(4)})`;

export const grey = (v) => [v, v, v, 1];
export const black = (alpha) => [0, 0, 0, alpha / 255];
/** See-through white. The cards have always mixed it by light, not by number, which makes faint white brighter. */
export const white = (alpha) => [255, 255, 255, toScreen(alpha / 255)];
function toScreen(v) { return v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055; }

/** Towards white (t > 0) or black (t < 0). */
export const shade = ([r, g, b, a], t) => [r, g, b].map((v) => (t > 0 ? v + (255 - v) * t : v * (1 + t))).concat(a);

export function mix(a, b, t) {
  const k = Math.min(1, Math.max(0, t));
  return a.map((v, i) => v + (b[i] - v) * k);
}

/** The same colour at strength f, safe above 1. */
export const faint = ([r, g, b, a], f) => [r, g, b, a * Math.min(1, Math.max(0, f))];

/** How light a colour looks: 0 to 2550. */
export const lightness = ([r, g, b]) => r * 3 + g * 6 + b;

export function toHsv([r, g, b]) {
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  const h = d === 0 ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, max === 0 ? 0 : d / max, max / 255];
}

export function fromHsv(h, s, v) {
  const f = (n) => { const k = (n + h / 60) % 6; return 255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1))); };
  return [f(5), f(3), f(1), 1];
}

const linear = (v) => (v / 255 <= 0.03928 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4);
const luminance = ([r, g, b]) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);

/** Contrast between two solid colours, 1 to 21. */
function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

/** Lightens a colour just enough to be read on a dark background. */
export function readable(c, on, least = 3) {
  let t = 0;
  while (t < 1 && contrast(shade(c, t), on) < least) t += 0.05;
  return t ? shade(c, t) : c;
}

/** The colour of a statistic: red at 0, yellow at a half, green at 1. */
export const level = (v) => [Math.min(238, 510 * (1 - v)), Math.min(208, 460 * v), 40, 1];
export const levelInk = (v) => css(level(v));
