// The wire to the program: files, windows and pictures live on the other side.

async function post(call, body = {}) {
  const r = await fetch(`/api/${call}`, { method: "POST", body: body instanceof Blob ? body : JSON.stringify(body) });
  if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error || "StatRacers did not answer.");
  return r;
}

/** Asks the program something. Rejects with a sentence that can be shown. */
export const ask = async (call, body) => (await post(call, body)).json();

/** A picture file as a Blob. With `preview` also of the kinds that can only be imported from. */
export const picture = async (path, preview = false) => (await post("picture", { path, preview })).blob();

/** What the program tells the interface: { close, drop, drag }. */
export const listen = (on) => { window.statracers = (e) => on[e.type]?.(e); };
