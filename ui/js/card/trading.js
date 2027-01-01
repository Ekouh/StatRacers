// The two sides of the Trading Card, drawn on a grid of 750 x 1050 (2.5 x 3.5 inches at 300 dots per inch).
import { black, colour, faint, grey, lightness, mix, readable, shade, white } from "../core/colour.js";
import { cardTitle, traitKey } from "../core/rules.js";
import { Cache, cardLight, CENTRE, cover, LEFT, newCanvas, Pen, RIGHT } from "./pen.js";

export const W = 750, H = 1050;
const GAP = 0.5, BORDER = 18, WHITE = white(255);
/** Dark grey-black of the border and the card's edge: the same for every driver. */
export const BOX = [23, 26, 32, 1];
/** How strongly each corner catches the light: top left, top right, bottom right, bottom left. */
export const CORNERS = [0.08, 0.02, -0.12, -0.02];

const borders = new Cache(4), layers = {};

/** One continuous bevelled border. It never changes, so it is drawn once for each size. */
function border(scale) {
  return borders.get(scale, () => {
    const sheet = newCanvas(W * scale, H * scale), c = sheet.getContext("2d"), q = new Pen(c, false, 0);
    c.scale(scale, scale);
    q.rim(BORDER, BORDER, W - 2 * BORDER, H - 2 * BORDER, 14, black(120));
    const bands = [[0, -0.3], [2, 0.085], [6, 0.035], [12, 0], [16, -0.25], [18, -0.6]], step = 0.25;
    for (let d = 0; d < BORDER; d += step) {
      const n = bands.findIndex((b) => b[0] > d + step / 2), [a, b] = [bands[n - 1], bands[n]];
      const tone = a[1] + ((b[1] - a[1]) * (d + step / 2 - a[0])) / (b[0] - a[0]);
      const at = [[d, d], [W - d, d], [W - d, H - d], [d, H - d]], e = d + step * 1.6, inner = [[e, e], [W - e, e], [W - e, H - e], [e, H - e]];
      for (let i = 0; i < 4; i++) {
        const j = (i + 1) % 4;
        q.trace([at[i], at[j], inner[j], inner[i]]);
        c.fillStyle = q.along(...at[i], ...at[j], [[0, shade(BOX, tone + CORNERS[i] * 0.4)], [1, shade(BOX, tone + CORNERS[j] * 0.4)]]);
        c.fill();
      }
    }
    return sheet;
  });
}

/** A spare sheet of the card's size, for things that fade out. */
function layer(name, scale) {
  const w = Math.round(W * scale), h = Math.round(H * scale);
  let sheet = layers[name];
  if (!sheet || sheet.width !== w || sheet.height !== h) sheet = layers[name] = newCanvas(w, h);
  const c = sheet.getContext("2d");
  c.setTransform(1, 0, 0, 1, 0, 0); c.globalCompositeOperation = "source-over"; c.clearRect(0, 0, w, h); c.scale(scale, scale);
  c.imageSmoothingQuality = "high";
  return [sheet, c];
}

/** Fades what is on a sheet to nothing between two heights. */
function fade(c, from, to) {
  const g = c.createLinearGradient(0, from, 0, to);
  for (let i = 0; i <= 8; i++) { const s = i / 8; g.addColorStop(s, `rgba(0,0,0,${1 - s * s * (3 - 2 * s)})`); }
  c.globalCompositeOperation = "destination-in";
  c.fillStyle = g; c.fillRect(0, 0, W, H);
}

/** Polished lettering: top-to-bottom shade plus still, slanted reflections, sized from the letter height. */
function polished(q, s, x, y, size, ink) {
  const h = q.cap * size, top = y - h / 2, w = q.width(s, size), smooth = (t) => t * t * (3 - 2 * t);
  q.print(s, x, y, LEFT, size, q.along(0, top, 0, top + h, [0, 0.25, 0.5, 0.75, 1].map((t) => [t, mix(shade(ink, 0.12), shade(ink, -0.34), smooth(t))])));
  const light = (along) => {
    let l = 0;
    for (const [at, half, power] of [[0.24, 1, 0.85], [0.76, 0.75, 0.6]]) { const d = 1 - Math.min(1, Math.abs((along - w * at) / (half * h))); l = Math.max(l, power * smooth(d)); }
    // a slim companion line just behind the main reflection
    return Math.max(l, 0.45 * (1 - Math.min(1, Math.abs((along - w * 0.24 - 1.5 * h) / (0.28 * h)))));
  };
  const from = -0.4 * h, length = w + 0.8 * h, hi = mix(ink, WHITE, 0.8), k = length / (1 + 0.75 * 0.75), stops = [];
  for (let i = 0; i <= 90; i++) stops.push([i / 90, faint(hi, 0.85 * light(from + (length * i) / 90))]);
  q.print(s, x, y, LEFT, size, q.along(x + from, y, x + from + k, y + 0.75 * k, stops));
}

/**
 * @param c      2D context, scaled so that one unit is one card unit
 * @param back   which side
 * @param scale  pixels per card unit, for the sheets drawn on the side
 * @param screen true in the program (shows the helmet when there is no portrait)
 * @param games  game statistics in place of the driver statistics, as on the Info Card
 */
export function drawTrading(c, p, art, { back = false, scale = 1, screen = false, games = null } = {}) {
  const q = new Pen(c, p.italic, GAP);
  const main = colour(p.primary), dark = colour(p.secondary), aura = colour(p.glowColour || p.primary), g = p.glow / 50;
  // light primary colours get dark lettering
  const onMain = lightness(main) > 1500 ? [0, 0, 0, 1] : WHITE;
  const poly = (points, fill) => {
    for (const d of [9, 6, 3]) q.fill(points.map(([x, y]) => [x, y + d]), black(40));
    q.lit(points, fill); q.outline(points, shade(fill, -0.1), 1);
  };
  /** One line, shrunk only if it would leave its box. */
  const text = (x, y, side, s, size, ink, max) => {
    const z = q.fit(s, size, max);
    q.print(s, x + 1.5, y + 1.5, side, z, black(ink === WHITE ? 200 : 40));
    q.print(s, x, y, side, z, q.metal(y, z, ink));
    return z;
  };

  c.save();
  c.beginPath(); c.rect(0, 0, W, H); c.clip();
  q.rect(0, 0, W, H, dark);
  const ground = art.background(p);
  if (ground) c.drawImage(ground, ...cover(ground, W, H), 0, 0, W, H);
  cardLight(q, W, H, aura, g, [p.glowX, p.glowY], art.isOpen(p), false);
  if (back) drawBack(); else drawFront();
  c.drawImage(border(scale), 0, 0, W, H);
  c.restore();

  function drawFront() {
    const portrait = art.portrait;
    if (portrait) {
      // fills the window above the name, following the portrait's zoom and position
      const k = Math.max(W / portrait.width, 850 / portrait.height) * p.zoom, w = portrait.width * k, h = portrait.height * k;
      const x = W / 2 + p.pan[0] - w / 2, y = 425 + p.pan[1] - h / 2;
      if (g > 0) {
        const [sheet, s] = layer("light", scale), light = art.outline(aura, g, w, 1.3);
        s.drawImage(light.sheet, x - light.edge * w, y - light.edge * w, w * (1 + 2 * light.edge), h + 2 * light.edge * w);
        fade(s, 425, 629); c.drawImage(sheet, 0, 0, W, H);
      }
      const [sheet, s] = layer("portrait", scale);
      s.save(); s.beginPath(); s.rect(0, 0, W, 850); s.clip(); s.drawImage(portrait.picture, x, y, w, h); s.restore();
      fade(s, 595, 790.5); c.drawImage(sheet, 0, 0, W, H);
    } else if (screen) {
      const t = art.helmet, w = (t.width * 430) / t.height;
      c.drawImage(t, (W - w) / 2, 190, w, 430);
      text(W / 2, 680, CENTRE, "ADD A PORTRAIT", 34, white(90), 600);
    }
    poly([[0, 0], [210, 0], [160, 140], [0, 140]], main);
    text(98, 76, CENTRE, p.number, 72, onMain, 130);
    const logo = art.logo;
    if (logo) {
      const k = Math.min(190 / logo.width, 120 / logo.height), w = logo.width * k, h = logo.height * k;
      // the gap above the visible part of the logo matches the gap to its right, measured from the border
      const gap = Math.min(22, Math.max(7, (W - BORDER - (625 - w / 2 + w * logo.seen.right)) / 2));
      c.drawImage(logo.picture, W - BORDER - gap - w * logo.seen.right, BORDER + gap - h * logo.seen.top, w, h);
    }
    poly([[0, 800], [W, 760], [W, H], [0, H]], [10, 14, 24, 228 / 255]);
    poly([[0, 790], [W, 750], [W, 768], [0, 808]], main);
    text(40, 870, LEFT, p.name.toUpperCase(), 58, WHITE, 670);
    // dark team colours are lifted, so the name can be read on the dark panel
    const team = p.team.toUpperCase(), tone = readable(main, [18, 21, 28, 1]), z = q.fit(team, 30, 670);
    q.print(team, 41.5, 936.5, LEFT, z, black(200));
    if (team) polished(q, team, 40, 935, z, tone);
    q.rect(40, 965, 670, 3, main);
    const flag = art.flag(p.nationality);
    if (flag) c.drawImage(flag, 40, 985, 52, 39);
    text(flag ? 108 : 40, 1005, LEFT, p.nationality, 24, WHITE, 370);
    if (p.age) text(710, 1005, RIGHT, `Age ${p.age}`, 24, WHITE, 160);
  }

  function drawBack() {
    q.rect(0, 0, W, H, black(90));
    poly([[0, 0], [W, 0], [W, 88], [0, 88]], main);
    text(36, 53, LEFT, p.name.toUpperCase(), 36, onMain, 515);
    if (p.number) text(712, 53, RIGHT, `#${p.number}`, 36, onMain, 140);
    // cut-corner section with a slanted title tab, matching the Info Card
    const head = (y, h, title) => {
      const k = 18, points = [[30, y], [720 - k, y], [720, y + k], [720, y + h], [30 + k, y + h], [30, y + h - k]];
      poly(points, [25, 27, 33, 1]);
      q.outline(points, grey(62), 1.2);
      q.line(30, y, 720 - k, y, faint(shade(main, -0.1), 0.6), 1.6);
      const size = q.fit(title, 20, 400), tab = 20 + q.width(title, size);
      poly([[30, y], [56 + tab, y], [30 + tab, y + 34], [30, y + 34]], main);
      text(42, y + 17, LEFT, title, size, onMain, 400);
    };
    head(100, 338, games?.title ?? "DRIVER STATISTICS");
    text(696, 118, RIGHT, `Morale ${p.morale}%`, 21, WHITE, 280);
    if (games) {
      const step = Math.min(46, (9 * 32) / games.lines.length), high = Math.min(23, step * 0.63);
      games.lines.forEach((l, i) => {
        const y = 155 + (step - 32) / 2 + i * step, v = q.fit(l.value, high, games.one ? 320 : 250), wide = q.width(l.value, v);
        if (i) q.groove(44, y - step / 2, 658);
        text(702, y, RIGHT, l.value, v, WHITE, 320);
        const room = 652 - wide - 22;
        if (games.one) return text(50, y, LEFT, l.name, high, WHITE, room);
        const g = q.fit(l.game, high * 0.75, 170);
        text(702 - wide - 16, y, RIGHT, l.game, g, grey(211), 170);
        text(50, y, LEFT, l.name, high, WHITE, room - q.width(l.game, g) - 14);
      });
    } else art.catalog.stats.forEach((stat, i) => {
      const y = 155 + i * 32;
      q.badge(art.icon(stat.icon), 54, y, 12, main, true);
      text(78, y, LEFT, stat.name, 20, WHITE, 270);
      text(420, y, RIGHT, String(p.level[i] ?? "–"), 20, WHITE, 60);
      q.bar(440, y - 8, 262, 16, (p.level[i] ?? 0) / 100);
    });
    head(448, 204, "TRAITS");
    p.traits.forEach((t, i) => {
      const y = 503 + i * 31;
      q.badge(art.icon(art.trait(traitKey(t))?.icon), 54, y, 12.5, main, false);
      text(80, y, LEFT, cardTitle(t, true), 20, WHITE, 630);
    });
    head(662, 170, "BIOGRAPHY");
    if (p.biography) { const [s, size] = q.settle(p.biography, 652, 114, 1.38, 27, 8); q.paragraph(s, 50, 708, 656, 116, size, 1.38, false, []); }
    head(842, 138, "CAREER");
    p.career.slice(0, 3).forEach((cells, row) => cells.slice(0, 5).forEach((cell, col) => {
      const [x, max] = [[44, 70], [125, 215], [355, 215], [578, 58], [645, 58]][col];
      text(x, 897 + row * 29, LEFT, cell, 17, WHITE, max);
    }));
    if (p.quote) q.paragraph(`“${p.quote}”`, 40, 988, W - 80, 44, 22, 1.38, true, []);
  }
}
