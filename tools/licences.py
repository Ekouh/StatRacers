"""Writes assets/licences/licences.txt: the licence of everything from others that is inside the two programs.
Run `python tools/licences.py` after the building blocks in Cargo.toml have changed. Needs only what a build has downloaded."""
import json, pathlib, re, subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT, FROM = ROOT / "assets/licences", ROOT / "tools/licences"
WANTED = re.compile(r"(?i)(licen[sc]e|copying|unlicense|notice)")
#: where a part's own folder has no licence file, the text comes from its public source
ELSEWHERE = {"webview2-com": "webview2-rs.txt", "webview2-com-sys": "webview2-rs.txt"}


def parts():
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", "x86_64-pc-windows-msvc"], cwd=ROOT, capture_output=True, check=True).stdout)
    package, node = {p["id"]: p for p in meta["packages"]}, {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, todo = set(), list(meta["workspace_members"])
    while todo:
        i = todo.pop()
        # what only helps while building, macros among them, is not in the finished program
        if i in seen or any("proc-macro" in t["kind"] for t in package[i]["targets"]): continue
        seen.add(i)
        todo += [d["pkg"] for d in node[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((package[i] for i in seen - set(meta["workspace_members"])), key=lambda p: p["name"])


def text_of(p):
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and WANTED.match(f.name))
    # where one may choose, MIT is chosen, or what else there is
    mit = [f for f in files if "MIT" in f.name.upper()]
    if " OR " in p["license"].upper() and mit: files = mit + [f for f in files if "UNICODE" in f.name.upper()]
    if not files: files = [FROM / "from" / ELSEWHERE[p["name"]]]
    return "\n\n".join(tidy(f.read_text(encoding="utf-8", errors="replace")) for f in files)


def tidy(t): return "\n".join(l.rstrip() for l in t.replace("\ufeff", "").replace("\r", "").replace("\f", "").strip("\n").split("\n"))


def main():
    line = "=" * 78
    blocks = {}
    for p in parts(): blocks.setdefault(text_of(p), []).append(f"{p['name']} {p['version']}  ({p['license']})")
    sym = [l.split("\t") for l in (FROM / "symbols.tsv").read_text(encoding="utf-8").splitlines()]
    made = [
        ("Rust standard library  (MIT OR Apache-2.0)", tidy((FROM / "from/rust.txt").read_text(encoding="utf-8"))),
        ("Parts that come with the Rust standard library  (MIT OR Apache-2.0)", tidy((FROM / "from/rust-parts.txt").read_text(encoding="utf-8"))),
        ("Microsoft Edge WebView2 loader", tidy((FROM / "from/webview2.txt").read_text(encoding="utf-8"))),
        ("Flags: flag-icons  (MIT)", tidy((FROM / "from/flag-icons.txt").read_text(encoding="utf-8"))),
        ("Trait symbols: game-icons.net  (CC BY 3.0)", "https://creativecommons.org/licenses/by/3.0/\nChanged for StatRacers: recolored, and set on a badge with shading.\nWhere two artists drew a symbol of the same name, both are named.\n\n"
            + "\n".join(f"{t:<34}{n:<26}{a}" for t, n, a in sym)),
        ("Card lettering: Pro Racing Slant", "By Muhamad Yusron Billah, Sronstudio, https://www.sronstudio.com\nAll rights reserved by the designer. Not free to use in other work.\nThe upright letters are a changed copy of it, without the slant."),
    ]
    made += [("\n".join(names), text) for text, names in sorted(blocks.items(), key=lambda b: b[1][0])]
    text = "What is inside StatRacers from others, and under which license\n\n" + "\n\n".join(f"{line}\n{names}\n{line}\n\n{t}" for names, t in made) + "\n"
    (OUT / "licences.txt").write_text(text, encoding="utf-8", newline="\n")
    print(f"{sum(map(len, blocks.values()))} building blocks, {len(blocks)} different texts, {len(text) // 1024} KB")


if __name__ == "__main__": main()
