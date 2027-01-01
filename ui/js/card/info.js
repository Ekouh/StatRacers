// The Info Card, drawn on a grid of 1224 x 1680.
import { black, colour, css, faint, grey, lightness, shade, white } from "../core/colour.js";
import { briefOf, cardTitle, traitKey } from "../core/rules.js";
import { cardLight, CENTRE, cover, LEFT, Pen, RIGHT } from "./pen.js";

export const W = 1224, H = 1680;
/** Letter spacing in card units. */
export const GAP = 0.7;
/** Corners of the box behind the racing number. */
export const NUMBER_BOX = [[36, 16], [232, 16], [148, 134], [8, 134]];
/** The biography's box: x, y, width, height, line spacing, largest size. */
/** Statistic bars: where they start, and their width without and with room for + and -. */
export const BAR = { x: 970, w: [214, 160] };
export const BIO = { x: 728, y: 933, w: 452, h: 326, gap: 1.42, max: 35 };
const WHITE = white(255), LIGHT = grey(211), INK = [12, 12, 15, 232 / 255], TAU = Math.PI * 2;
const CAREER = { x: [46, 190, 560, 930, 1070], room: [130, 355, 355, 125, 110], head: ["Season", "Team", "Championship", "Position", "Points"] };

/** Splits a text at the space nearest its middle. */
function halves(s) {
  const spaces = [...s.matchAll(/ /g)].map((m) => m.index);
  if (!spaces.length) return null;
  const at = spaces.reduce((a, b) => (Math.abs(b * 2 - s.length) < Math.abs(a * 2 - s.length) ? b : a));
  return [s.slice(0, at), s.slice(at + 1)];
}

/** Top left of a logo of size w x h, tucked into the top right corner. `seen` is its visible part. */
function logoSpot(w, h, seen) {
  const right = Math.max(8, (W - (1060 + w * (seen.right - 0.5))) / 2);
  const top = Math.max(8, (88 + h * (seen.top - 0.5)) / 2);
  const foot = top + h * (seen.bottom - seen.top);
  // clear of the slanted end of the header
  const slant = foot > 92 ? ((foot - 92) * 64) / 65 + 6 : 0;
  return [W - Math.max(right, slant) - w * seen.right, top - h * seen.top];
}

/** Where the portrait lies: x, y, width, height. */
function portraitPlace(p, picture) {
  const k = Math.max(505 / picture.width, 740 / picture.height) * p.zoom, w = picture.width * k, h = picture.height * k;
  return [252.5 + p.pan[0] - w / 2, 480 + p.pan[1] - h / 2, w, h];
}

/** Middle and height of each line of game statistics; fewer lines stand further apart. */
export const gameLine = (i, n) => { const step = Math.min(54, (9 * 36.5) / n); return [525 + (step - 36.5) / 2 + i * step, step]; };

/**
 * @param c      2D context, scaled so that one unit is one card unit
 * @param p      the profile
 * @param art    pictures from `Gallery`
 * @param screen true in the program (room for the + and - buttons), false in an exported picture
 * @param hide   names of texts that are being typed right now and are shown by their text box instead
 * @param games  game statistics in place of the driver statistics: { title, one, lines: [{ name, game, value }] }
 */
export function drawInfo(c, p, art, { screen = false, hide = new Set(), games = null } = {}) {
  const q = new Pen(c, p.italic, GAP);
  const main = colour(p.primary), dark = colour(p.secondary), aura = colour(p.glowColour || p.primary), g = p.glow / 50;
  // titles on very light colours are dark, so they can be read
  const onMain = lightness(main) > 2000 ? grey(16) : WHITE;

  const poly = (points, fill, line) => {
    for (const d of [14, 11, 8, 5, 2.5]) q.fill(points.map(([x, y]) => [x + d * 0.8, y + d]), black(30));
    q.lit(points, fill);
    q.outline(points, line ? line[0] : shade(fill, -0.1), line ? line[1] : 1);
    q.line(points[0][0] + 2, points[0][1] + 1.5, points[1][0] - 2, points[1][1] + 1.5, white(120), 2);
  };
  const EDGE = [grey(75), 1.5];
  // box with the top right and bottom left corners cut off
  const cut = (x, y, w, h, k, fill) => poly([[x, y], [x + w - k, y], [x + w, y + k], [x + w, y + h], [x + k, y + h], [x, y + h - k]], fill, EDGE);

  const shadow = (x, y, side, s, size, soft = 1) => { for (const [d, n] of [[4.5, 60], [3.2, 100], [1.8, 210]]) q.print(s, x + d * 0.8, y + d, side, size, black(n * soft)); };
  const text = (x, y, side, s, size, ink) => { shadow(x, y, side, s, size); q.print(s, x, y, side, size, q.metal(y, size, ink)); };
  // bold is made by overprinting, because the font has one weight
  const bold = (x, y, side, s, size, ink = WHITE) => {
    shadow(x + 1, y, side, s, size, ink === WHITE ? 1 : 0.12);
    const fill = q.metal(y, size, ink);
    for (const d of [0, 0.5, 1, 1.5]) q.print(s, x + (d * size) / 36, y, side, size, fill);
  };
  // coloured light behind the most important words
  const halo = (x, y, side, s, size) => {
    if (!g || !s) return;
    for (const [r, a] of [[6, 0.07], [3, 0.13]]) for (let i = 0; i < 8; i++) { const t = (i * Math.PI) / 4; q.print(s, x + r * Math.cos(t), y + r * Math.sin(t), side, size, faint(aura, a * g)); }
  };
  const panel = (x, y, w, h, title) => {
    cut(x, y, w, h, 18, INK);
    const size = q.fit(title, 27, w - 130), tab = q.width(title, size) + 48;
    poly([[x, y], [x + tab + 36, y], [x + tab, y + 43], [x, y + 43]], main);
    bold(x + 26, y + 22, LEFT, title, size, onMain);
  };

  // ---- ground
  c.save();
  c.beginPath(); c.rect(0, 0, W, H); c.clip();
  q.rect(0, 0, W, H, dark);
  const ground = art.background(p);
  if (ground) c.drawImage(ground, ...cover(ground, W, H), 0, 0, W, H);
  cardLight(q, W, H, aura, g, [p.glowX, p.glowY], art.isOpen(p), true);
  q.line(0, 0, W, 0, white(120), 3); q.line(0, 0, 0, H, white(70), 3);
  q.line(0, H, W, H, black(190), 4); q.line(W, 0, W, H, black(150), 4);

  const portrait = art.portrait;
  if (portrait) {
    c.save();
    c.beginPath(); c.rect(0, 110, 505, 740); c.clip();
    const [x, y, w, h] = portraitPlace(p, portrait);
    if (g > 0) { const light = art.outline(aura, g, w); c.drawImage(light.sheet, x - light.edge * w, y - light.edge * w, w * (1 + 2 * light.edge), h + 2 * light.edge * w); }
    c.globalAlpha = 130 / 255; c.drawImage(portrait.black, x + 10, y + 8, w, h); c.globalAlpha = 1;
    c.drawImage(portrait.picture, x, y, w, h);
    c.restore();
  }

  // ---- header, racing number box and stripes
  poly([[300, 0], [1224, 0], [1224, 100], [1160, 165], [240, 165]], INK);
  poly([[0, 0], [260, 0], [140, 150], [0, 150]], main);
  poly(NUMBER_BOX, INK, EDGE);
  poly([[268, 0], [312, 0], [192, 150], [148, 150]], WHITE);
  if (!hide.has("number")) {
    // the box leans: this is the middle and width of the part that is free over the whole height of the digits
    const size = q.fit(p.number, 86, 118);
    halo(97, 76, CENTRE, p.number, size); bold(97, 76, CENTRE, p.number, size);
  }
  if (!hide.has("name")) {
    const name = p.name.toUpperCase(), size = q.fit(name, 60, 560);
    halo(345, 62, LEFT, name, size); bold(345, 62, LEFT, name, size);
  }
  poly([[328, 101], [895, 101], [890, 107], [323, 107]], main);
  if (!hide.has("team")) {
    const team = p.team.toUpperCase(), size = q.fit(team, 33, 440);
    halo(445, 136, LEFT, team, size); text(445, 136, LEFT, team, size, WHITE);
  }
  const logo = art.logo;
  if (logo) {
    const k = Math.min(250 / logo.width, 125 / logo.height) * p.logoZoom, w = logo.width * k, h = logo.height * k;
    const [x, y] = logoSpot(w, h, logo.seen).map((v, i) => v + p.logoPan[i]);
    c.globalAlpha = 150 / 255; c.drawImage(logo.black, x + 5, y + 5, w, h); c.globalAlpha = 1;
    c.drawImage(logo.picture, x, y, w, h);
  }

  // ---- nationality, age, car number
  poly([[528, 192], [928, 192], [904, 410], [828, 438], [528, 438]], INK, EDGE);
  const flag = art.flag(p.nationality);
  if (flag) {
    for (const d of [7, 4, 2]) q.rect(550 + d, 212 + d, 64, 46, black(60), 2);
    c.drawImage(flag, 550, 212, 64, 46);
    q.corners(550, 212, 64, 46, [white(95), [128, 128, 128, 0], black(90), [128, 128, 128, 0]]);
    c.strokeStyle = css(white(110)); c.lineWidth = 1.5; c.strokeRect(550, 212, 64, 46);
  }
  c.beginPath(); c.arc(581, 304, 13, 0, TAU); c.fillStyle = "#fff"; c.fill();
  q.rect(561, 320, 40, 20, WHITE, 10);
  text(578, 390, CENTRE, "#", 56, WHITE);
  [["Nationality", p.nationality, "nationality"], ["Age", p.age, "age"], ["Car Number", p.number, ""]].forEach(([label, v, id], i) => {
    const y = 228 + i * 75;
    text(650, y, LEFT, label, q.fit(label, 23, 240), LIGHT);
    const size = q.fit(v, 27, 240);
    // long country names go on two lines, so they stay readable
    const two = i === 0 && size < 20 ? halves(v) : null;
    if (hide.has(id)) { /* its text box shows it */ }
    else if (two) { const z = Math.min(...two.map((t) => q.fit(t, 18, 240))); two.forEach((t, n) => bold(650, y + 20 + n * 17, LEFT, t, z)); }
    else if (i < 2) bold(650, y + 30, LEFT, v, size);
    else text(650, y + 30, LEFT, v, size, WHITE);
    if (i < 2) q.groove(542, y + 52, 340);
  });

  // ---- morale ring
  cut(943, 192, 244, 246, 16, INK);
  bold(1065, 218, CENTRE, "Morale", 25);
  q.glow(1065, 326, 118, faint(aura, 0.3 * g));
  const part = p.morale / 100, ring = (share, r, width, stops) => {
    if (share <= 0) return;
    const fill = c.createConicGradient(-Math.PI / 2, 1065, 326);
    for (const [at, k] of stops) fill.addColorStop(at, css(k));
    c.beginPath(); c.arc(1065, 326, r, -Math.PI / 2, -Math.PI / 2 + share * TAU); c.strokeStyle = fill; c.lineWidth = width; c.stroke();
  };
  ring(1, 66, 20, [[0, grey(8)], [1, grey(8)]]);
  ring(1, 66, 15, [0, 0.25, 0.5, 0.75, 1].map((a, i) => [a, grey(i % 2 ? 68 : 34)]));
  ring(part, 66, 15, [[0, shade(main, -0.35)], [Math.max(part, 0.01), shade(main, 0.35)]]);
  ring(part, 70.5, 3, [[0, white(120)], [1, white(120)]]);
  ring(part, 60, 2.5, [[0, black(90)], [1, black(90)]]);
  const morale = `${p.morale}%`, size = q.fit(morale, 36, 98);
  halo(1065, 326, CENTRE, morale, size); text(1065, 326, CENTRE, morale, size, WHITE);

  // ---- statistics
  panel(505, 460, 697, 386, games?.title ?? "DRIVER STATISTICS");
  if (games) {
    // few lines stand further apart, so the panel stays filled
    games.lines.forEach((l, i) => {
      const [y, step] = gameLine(i, games.lines.length), high = Math.min(26, step * 0.6);
      if (i) q.groove(522, y - step / 2, 662);
      const v = q.fit(l.value, high, games.one ? 320 : 250), wide = q.width(l.value, v);
      text(1184, y, RIGHT, l.value, v, WHITE);
      if (games.one) return text(538, y, LEFT, l.name, q.fit(l.name, high, 646 - wide - 24), WHITE);
      const g = q.fit(l.game, high * 0.72, 170), room = 646 - wide - 24;
      text(1184 - wide - 18, y, RIGHT, l.game, g, LIGHT);
      text(538, y, LEFT, l.name, q.fit(l.name, high, room - q.width(l.game, g) - 14), WHITE);
    });
  } else art.catalog.stats.forEach((stat, i) => {
    const y = 525 + i * 36.5;
    if (i) q.groove(522, y - 18.5, 662);
    q.badge(art.icon(stat.icon), 538, y, 16.5, main, true);
    text(562, y, LEFT, stat.name, q.fit(stat.name, 22, 270), WHITE);
    text(958, y, RIGHT, p.level[i] == null ? "–" : `${p.level[i]} / 100`, 22, WHITE);
    q.bar(BAR.x, y - 10, BAR.w[+screen], 20, (p.level[i] ?? 0) / 100);
  });

  // ---- traits
  panel(22, 862, 640, 420, "TRAITS");
  for (let i = 0; i < 5; i++) {
    const y = 946 + i * 70, t = p.traits[i];
    cut(39, y - 31, 606, 63, 10, [24, 24, 29, 1]);
    if (!t) continue;
    const trait = art.trait(traitKey(t)), name = cardTitle(t, false), brief = briefOf(t, trait);
    q.badge(art.icon(trait?.icon), 76, y, 24, main, false);
    text(114, y - 10, LEFT, name, q.fit(name, 21, 522), WHITE);
    text(114, y + 14, LEFT, brief, q.fit(brief, 16, 522), LIGHT);
  }

  // ---- biography
  panel(680, 862, 522, 420, "BIOGRAPHY");
  q.rect(698, 925, 16, 334, faint(main, 0.16));
  q.down(704, 925, 4, 334, [[0, shade(main, 0.5)], [1, shade(main, -0.5)]]);
  if (p.biography && !hide.has("biography")) { const [s, size] = q.settle(p.biography, BIO.w, BIO.h, BIO.gap, BIO.max, 7); q.paragraph(s, BIO.x, BIO.y, BIO.w, BIO.h, size, BIO.gap, false, [3.2, 1.8]); }

  // ---- career
  panel(22, 1300, 1180, 210, "CAREER HISTORY");
  for (let i = 0; i < 3; i++) cut(36, 1375 + i * 44, 1152, 40, 9, [26, 26, 31, 1]);
  [CAREER.head, ...p.career.slice(0, 3)].forEach((cells, row) => {
    const y = row ? 1351 + row * 44 : 1359;
    cells.slice(0, 5).forEach((cell, col) => { if (!row || !hide.has(`career-${row - 1}-${col}`)) text(CAREER.x[col], y, LEFT, cell, q.fit(cell, 20, CAREER.room[col]), WHITE); });
  });

  // ---- quote
  if (p.quote && !hide.has("quote")) {
    const line = p.name ? `“${p.quote}” — ${p.name}` : `“${p.quote}”`;
    // long quotes are split into two even lines, or three if they need it
    const one = q.width(line, 28), w = one > 1000 ? Math.min(1080, Math.max(700, one * 0.56)) : 1080;
    q.glow(612, 1584, 330, faint(aura, 0.14 * g));
    let size = 28;
    while (size > 18 && q.lines(line, size, w, 1.42).lines.length > 3) size -= 0.5;
    q.paragraph(line, 612 - w / 2, 1520, w, 128, size, 1.42, true, [3.2, 1.8]);
  }

  // ---- footer stripes
  poly([[230, 1658], [830, 1658], [815, 1680], [212, 1680]], main);
  poly([[842, 1658], [895, 1658], [877, 1680], [824, 1680]], WHITE);
  poly([[1224, 1540], [1224, 1590], [1150, 1680], [1108, 1680]], main);
  c.restore();
}
