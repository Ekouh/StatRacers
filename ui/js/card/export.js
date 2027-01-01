// Finished cards as PNG files. The size never depends on the window.
import { drawInfo, H as INFO_H, W as INFO_W } from "./info.js";
import { newCanvas } from "./pen.js";
import { Scene } from "./scene.js";
import { drawTrading, H, W } from "./trading.js";

const TWICE = 2;
/** Room around a turned card. */
const SOLID = [1800, 2400];

/** What will be exported: { trading, threeD, back } gives a name and a size in pixels. */
export function plan({ trading, threeD, back }) {
  if (!trading) return { name: "Info Card", size: [INFO_W * TWICE, INFO_H * TWICE] };
  if (threeD) return { name: "Trading Card 3D", size: SOLID };
  return { name: `Trading Card ${back ? "Back" : "Front"}`, size: [W * TWICE, H * TWICE] };
}

/** `games` are the game statistics that stand in place of the driver statistics, if the person chose that. */
export function flat(profile, art, { trading, back, games, scale = TWICE }) {
  const sheet = trading ? newCanvas(W * scale, H * scale) : newCanvas(INFO_W * scale, INFO_H * scale), c = sheet.getContext("2d", { alpha: false });
  c.scale(scale, scale);
  if (trading) drawTrading(c, profile, art, { back, scale, games }); else drawInfo(c, profile, art, { games });
  return sheet;
}

/** An eighth of an inch on the grid of the Trading Card. */
const BLEED = 37.5;

/** Front and back for the print file. With `bleed` the outermost line of the border goes on around the card, so the card itself keeps its size. */
export function bothSides(store, art, scale = TWICE, bleed = false) {
  return [false, true].map((back) => {
    const card = flat(store.profile, art, { trading: true, back, games: store.onCard(true), scale });
    if (!bleed) return card;
    const m = Math.round(BLEED * scale), { width: w, height: h } = card, sheet = newCanvas(w + 2 * m, h + 2 * m), c = sheet.getContext("2d", { alpha: false });
    for (const [x, y, sw, sh, tx, ty, tw, th] of [
      [0, 0, 1, 1, 0, 0, m, m], [w - 1, 0, 1, 1, m + w, 0, m, m], [0, h - 1, 1, 1, 0, m + h, m, m], [w - 1, h - 1, 1, 1, m + w, m + h, m, m],
      [0, 0, w, 1, m, 0, w, m], [0, h - 1, w, 1, m, m + h, w, m], [0, 0, 1, h, 0, m, m, h], [w - 1, 0, 1, h, m + w, m, m, h], [0, 0, w, h, m, m, w, h],
    ]) c.drawImage(card, x, y, sw, sh, tx, ty, tw, th);
    return sheet;
  });
}

/** The turned card on a see-through background. */
export function solid(profile, art, yaw, pitch, games) {
  const scene = new Scene(newCanvas(...SOLID));
  for (const back of [false, true]) scene.print(+back, flat(profile, art, { trading: true, back, games }));
  scene.draw(yaw, pitch, H * TWICE, SOLID.map((v) => v - 60));
  const sheet = newCanvas(...SOLID);
  sheet.getContext("2d").drawImage(scene.canvas, 0, 0);
  scene.end();
  return sheet;
}

export const png = (sheet) => new Promise((ok, no) => sheet.toBlob((b) => (b ? ok(b) : no(new Error("The picture could not be drawn."))), "image/png"));
