// Where everything goes for a window of a given size. Sizes are in CSS pixels.

const CARD = 1224 / 1680, STACKED = 100, TABS = 44;

/**
 * Four arrangements, tried in this order:
 * A  two columns, the export bar under the card (large windows)
 * B  two columns, the export block at the foot of the second
 * C  one column with two tabs
 * D  like C, with the card's buttons in their own strip (smallest windows)
 */
export function arrange(W, H) {
  return (H >= 1160 && plan("A", W, H, Math.min(1.5, Math.max(1, H / 1360)))) || plan("B", W, H) || plan("C", W, H) || plan("D", W, H);
}

function plan(mode, W, H, u = 1) {
  const A = mode === "A", D = mode === "D", two = A || mode === "B", tight = !A && W < 1120;
  const top = A ? 64 * u : H >= 900 ? 52 : H >= 720 ? 48 : 44, foot = A ? 28 * u : H >= 720 ? 24 : 22;
  const margin = A ? 28 * u : tight ? 12 : 16, gap = A ? 20 * u : tight ? 12 : 16, col = A ? 432 * u : tight ? 336 : W < 1400 ? 360 : 376;
  const pad = A ? 28 * u : H >= 900 ? 14 : 12, bar = 72 * u, strip = D ? 44 : 0, least = D ? 0 : A ? 256 * u : 222;

  const full = H - top - foot - 8, stageH = full - (A ? bar + 16 * u : 0);
  const free = W - 2 * margin - (two ? 2 * (col + gap) : col + gap);
  // the card takes four fifths of the window's height, but at least 900 where there is room
  let h = Math.min(stageH - 2 * pad - strip, Math.max(900, 0.8 * H));
  h = Math.min(h, (free - 2 * Math.max(least, 12)) / CARD);
  if (!D && h < 0.8 * (stageH - 2 * pad)) return null;
  const w = h * CARD, stageW = D ? free : Math.min(free, w + 600 * u);
  const left = (W - stageW - (two ? 2 * (col + gap) : col + gap)) / 2;

  const box = (x, y, w, h) => ({ x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) });
  const first = left + stageW + gap, second = first + col + gap, last = two ? second : first;
  const under = A ? 0 : STACKED + 8, tabs = two ? 0 : TABS + 8;
  return {
    mode, u, two, top: Math.round(top), foot: Math.round(foot), margin: Math.round(left),
    stage: box(left, top, stageW, stageH),
    card: box((stageW - w) / 2, (stageH - strip - h) / 2, w, h),
    finish: A ? box(left, top + stageH + 16 * u, stageW, bar) : box(last, top + full - STACKED, col, STACKED),
    tabs: two ? null : box(first, top, col, TABS),
    driver: box(first, top + tabs, col, full - tabs - (two ? 0 : under)),
    design: box(last, top + tabs, col, full - tabs - under),
    page: box(first, top, col, full),
  };
}
