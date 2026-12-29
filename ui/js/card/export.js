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

export function flat(profile, art, { trading, back }) {
  const [w, h] = plan({ trading, back }).size, sheet = newCanvas(w, h), c = sheet.getContext("2d");
  c.scale(TWICE, TWICE);
  if (trading) drawTrading(c, profile, art, { back, scale: TWICE }); else drawInfo(c, profile, art);
  return sheet;
}

/** The turned card on a see-through background. */
export function solid(profile, art, yaw, pitch) {
  const scene = new Scene(newCanvas(...SOLID));
  for (const back of [false, true]) scene.print(+back, flat(profile, art, { trading: true, back }));
  scene.draw(yaw, pitch, H * TWICE, SOLID.map((v) => v - 60));
  const sheet = newCanvas(...SOLID);
  sheet.getContext("2d").drawImage(scene.canvas, 0, 0);
  scene.end();
  return sheet;
}

export const png = (sheet) => new Promise((ok, no) => sheet.toBlob((b) => (b ? ok(b) : no(new Error("The picture could not be drawn."))), "image/png"));
