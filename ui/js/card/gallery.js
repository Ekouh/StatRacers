// Every picture a card needs: icons, flags, tinted backgrounds, the portrait and the logo.
import { colour, css, faint } from "../core/colour.js";
import { Cache, cover, newCanvas } from "./pen.js";

const LONGEST = 2600, ENLARGED = 1700, SILHOUETTE = 512, VISIBLE = 24;

function load(src) {
  return new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => no(new Error(src)); i.src = src; });
}

/** The part of a picture that is not transparent, from 0 to 1. */
function visible(picture) {
  const k = Math.min(1, 400 / Math.max(picture.width, picture.height)), s = newCanvas(picture.width * k, picture.height * k), c = s.getContext("2d", { willReadFrequently: true });
  c.drawImage(picture, 0, 0, s.width, s.height);
  const { data } = c.getImageData(0, 0, s.width, s.height);
  let [l, t, r, b] = [s.width, s.height, 0, 0];
  for (let y = 0; y < s.height; y++) for (let x = 0; x < s.width; x++) if (data[(y * s.width + x) * 4 + 3] > VISIBLE) { l = Math.min(l, x); r = Math.max(r, x + 1); t = Math.min(t, y); b = Math.max(b, y + 1); }
  return r > l ? { left: l / s.width, top: t / s.height, right: r / s.width, bottom: b / s.height } : { left: 0, top: 0, right: 1, bottom: 1 };
}

/** One number for each point of a grey picture. */
function greys(c, w, h) {
  const { data } = c.getImageData(0, 0, w, h), out = new Uint8Array(w * h);
  for (let n = 0; n < out.length; n++) out[n] = data[n * 4];
  return out;
}

/** Fills a sheet with a grey pattern in a colour: mid grey (56) becomes exactly that colour. */
function tint(sheet, pattern, base) {
  const c = sheet.getContext("2d"), image = c.createImageData(sheet.width, sheet.height), out = new Uint32Array(image.data.buffer);
  const tone = Uint32Array.from({ length: 256 }, (_, g) => { const [r, gr, b] = base.map((v) => Math.min(255, Math.max(0, Math.trunc(v + (g - 56) * 1.2)))); return (255 << 24) | (b << 16) | (gr << 8) | r; });
  for (let n = 0; n < out.length; n++) out[n] = tone[pattern[n]];
  c.putImageData(image, 0, 0);
}

/** The picture's outline in one colour, at most `longest` pixels. */
function silhouette(picture, longest, fill) {
  const k = Math.min(1, longest / Math.max(picture.width, picture.height)), s = newCanvas(picture.width * k, picture.height * k), c = s.getContext("2d");
  c.imageSmoothingQuality = "high";
  c.drawImage(picture, 0, 0, s.width, s.height);
  c.globalCompositeOperation = "source-in"; c.fillStyle = fill; c.fillRect(0, 0, s.width, s.height);
  return s;
}

/** Small pictures are enlarged (at most 2.5 times) and sharpened lightly. Nothing is invented: it is the same picture, resampled. */
async function prepare(blob) {
  const raw = await createImageBitmap(blob, { imageOrientation: "from-image" }).catch(() => { throw new Error("the file is damaged, too large or not a picture."); });
  const longest = Math.max(raw.width, raw.height), k = longest > LONGEST ? LONGEST / longest : Math.min(2.5, Math.max(1, ENLARGED / longest));
  if (k === 1) return raw;
  const big = await createImageBitmap(raw, { resizeWidth: Math.max(1, Math.round(raw.width * k)), resizeHeight: Math.max(1, Math.round(raw.height * k)), resizeQuality: "high" });
  raw.close();
  if (k < 1) return big;
  const sheet = newCanvas(big.width, big.height), c = sheet.getContext("2d", { willReadFrequently: true });
  c.filter = `blur(${0.32 * k}px)`; c.drawImage(big, 0, 0);
  const soft = c.getImageData(0, 0, sheet.width, sheet.height).data;
  c.filter = "none"; c.clearRect(0, 0, sheet.width, sheet.height); c.drawImage(big, 0, 0);
  const image = c.getImageData(0, 0, sheet.width, sheet.height), d = image.data;
  for (let i = 0; i < d.length; i += 4) {
    if (!d[i + 3]) continue;
    for (let n = 0; n < 3; n++) { const by = d[i + n] - soft[i + n]; if (Math.abs(by) > 2) d[i + n] += by * 0.45; }
  }
  c.putImageData(image, 0, 0);
  big.close();
  return sheet;
}

export class Gallery {
  #icons = new Map(); #flags = new Map(); #grounds = new Map(); #tinted = new Cache(4); #outlines = new Cache(6); #small; #waiting = new Set(); #paths = { portrait: "", logo: "" }; #loading = {}; #offered = null;

  /** `fetchPicture(path)` gives the file as a Blob; `changed` is called when something new can be drawn. */
  constructor(catalog, fetchPicture, changed) {
    Object.assign(this, { catalog, fetchPicture, changed, portrait: null, logo: null, lost: new Set() });
    this.traits = new Map(catalog.traits.map((t) => [t.name, t]));
    this.flags = new Map(catalog.countries.map((c) => [c.name, c.flag]));
  }

  /** Fonts, icons and placeholders: needed before the first card is drawn. */
  async ready() {
    const icons = [...this.catalog.stats, ...this.catalog.traits].map((t) => t.icon);
    await Promise.all([
      document.fonts.load('20px "Pro Racing"'), document.fonts.load('italic 20px "Pro Racing"'),
      ...icons.map(async (f) => this.#icons.set(f, await load(`/assets/icons/${f}`))),
      load("/assets/placeholders/helmet.png").then((i) => { this.helmet = i; }),
    ]);
  }

  /** Something that can be drawn a moment later. */
  #soon(loading) { const p = loading.then(() => { this.#waiting.delete(p); this.changed(); }); this.#waiting.add(p); }

  /** Resolves when everything on this card is loaded, so an exported picture is never missing a part. */
  async settled(p) {
    this.flag(p.nationality); this.background(p);
    await this.show(p);
    while (this.#waiting.size) await Promise.all(this.#waiting);
  }

  icon(file) { return this.#icons.get(file); }
  trait(name) { return this.traits.get(name); }

  /** A flag, or nothing while it is still loading or when the country is unknown. */
  flag(country) {
    const file = this.flags.get(country);
    if (!file) return null;
    if (!this.#flags.has(file)) { this.#flags.set(file, null); this.#soon(load(`/assets/flags/${file}`).then((i) => this.#flags.set(file, i))); }
    return this.#flags.get(file);
  }

  #ground(name) { return this.catalog.backgrounds.find((b) => b.name === name); }
  isOpen(p) { return !!this.#ground(p.background)?.open; }

  /** The background of a card in its secondary colour, or nothing for a plain one. */
  background(p) {
    const file = this.#ground(p.background)?.file;
    if (!file) return null;
    if (!this.#grounds.has(file)) {
      this.#grounds.set(file, null);
      this.#soon(load(`/assets/backgrounds/${file}`).then((i) => {
        const s = newCanvas(i.width, i.height), c = s.getContext("2d", { willReadFrequently: true });
        c.drawImage(i, 0, 0);
        this.#grounds.set(file, { grey: greys(c, s.width, s.height), width: s.width, height: s.height });
      }));
    }
    const pattern = this.#grounds.get(file);
    if (!pattern) return null;
    const base = colour(p.secondary);
    return this.#tinted.get(file + css(base), () => {
      const s = newCanvas(pattern.width, pattern.height);
      tint(s, pattern.grey, base);
      return s;
    });
  }

  /** Reads a picture that was just chosen, also when its path is the same as before. Fails with a sentence when it is none, before the card has changed. */
  async offer(what, path) {
    this.#offered = { path, picture: await prepare(await this.fetchPicture(path)) };
    this.#paths[what] = null;
  }

  /** Small previews of all backgrounds in one colour, drawn onto the given canvases. */
  async previews(sheets, secondary) {
    this.#small ??= Promise.all(this.catalog.backgrounds.map(async ({ file }) => {
      const { width: w, height: h } = sheets[0], i = await load(`/assets/backgrounds/${file}`), c = newCanvas(w, h).getContext("2d", { willReadFrequently: true });
      c.imageSmoothingQuality = "high";
      // a cutout from the middle: the whole background would be too small to tell the patterns apart
      const [x, y, sw, sh] = cover(i, w, h), part = 0.36;
      c.drawImage(i, x + (sw * (1 - part)) / 2, y + (sh * (1 - part)) / 2, sw * part, sh * part, 0, 0, w, h);
      return greys(c, w, h);
    }));
    const all = await this.#small;
    sheets.forEach((s, n) => tint(s, all[n], colour(secondary)));
  }

  /** Follows the pictures named in the profile. Resolves to the names of those that could not be shown. */
  async show(p) {
    const failed = await Promise.all(["portrait", "logo"].map((what) => this.#take(what, p[what])));
    return failed.filter(Boolean);
  }

  #take(what, path) {
    if (this.#paths[what] === path) return this.#loading[what];
    return (this.#loading[what] = this.#load(what, path));
  }

  async #load(what, path) {
    this.#paths[what] = path;
    let art = null, problem = null;
    if (path) {
      try {
        const ready = this.#offered?.path === path ? this.#offered.picture : null;
        this.#offered = null;
        const picture = ready ?? (await prepare(await this.fetchPicture(path)));
        art = { picture, width: picture.width, height: picture.height, seen: visible(picture), black: silhouette(picture, 1200, "#000"), mask: silhouette(picture, SILHOUETTE, "#fff") };
      } catch (e) { problem = { what, path, reason: e.message }; }
    }
    // a newer choice may have been made while this one was loading
    if (this.#paths[what] !== path) return null;
    this[what] = art;
    if (problem) this.lost.add(what); else this.lost.delete(what);
    if (what === "portrait") this.#outlines = new Cache(6);
    this.changed();
    return problem;
  }

  /** Soft light around the portrait, `width` card units wide. `edge` is how far the sheet reaches past the picture. */
  outline(aura, g, width, spread = 1) {
    const { mask } = this.portrait, edge = 0.09;
    const wide = Math.round(width / 4) * 4;
    return this.#outlines.get(`${css(aura)}${g}|${wide}|${spread}`, () => {
      const pad = mask.width * edge, k = (mask.width / wide) * spread, one = newCanvas(mask.width, mask.height), o = one.getContext("2d");
      o.drawImage(mask, 0, 0);
      o.globalCompositeOperation = "source-in"; o.fillStyle = css(faint(aura, 1)); o.fillRect(0, 0, one.width, one.height);
      const sheet = newCanvas(mask.width + 2 * pad, mask.height + 2 * pad), c = sheet.getContext("2d");
      for (const [r, a] of [[20, 0.018], [13, 0.03], [7, 0.05]]) {
        c.globalAlpha = Math.min(1, a * g);
        for (let i = 0; i < 14; i++) { const t = (i / 14) * Math.PI * 2; c.drawImage(one, pad + Math.cos(t) * r * k, pad + Math.sin(t) * r * k); }
      }
      return { sheet, edge };
    });
  }
}
