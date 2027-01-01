"""Profiles for the tests, written in the file format of StatRacers 1.0."""
import atexit, shutil, struct, tempfile, zlib
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[2] / "assets"
HELMET, MARK = ASSETS / "placeholders/helmet.png", ASSETS / "placeholders/watermark.png"

FULL = f"""Driver Name=Lily Yoshimi
Racing Number=79
Nationality=Japan
Age=26
Team=Grip Runners
Primary Colour=#17CC7A
Secondary Colour=#2D261C
Portrait={HELMET}
Team Logo={MARK}
Biography=A talented and determined driver.\\n\\nVroom Vroom!!!
Quote=Keep pushing, that's the way forward.
Morale=78
Zoom=1
Move X=0
Move Y=0
Braking=16
Cornering=9
Smoothness=7
Overtaking=5
Consistency=9
Adaptability=13
Drifting=6
Feedback=11
Focus=20
Background=Grid
Glow=44
Glow Colour=#00927E
Italic Font=Off
Trait=Born Leader
Trait=Chatty
Trait=Big Crash at %Location Name% @ Las Vegas
Trait=Home Race Hero @ Suzuka
Career=2024 | REQUIEM | GT2 America | 6 | 196
Career=2025 | GRIP RUNNERS | F1 Esports | 8 | 178
"""


def folder(name="files"):
    """A new folder that is deleted when the tests end."""
    f = Path(tempfile.mkdtemp(prefix=f"statracers-{name}-"))
    atexit.register(shutil.rmtree, f, ignore_errors=True)
    return f


def photo(w, h):
    """A plain picture of any shape, as a PNG file."""
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    f = folder() / f"{w}x{h}.png"
    f.write_bytes(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress((b"\0" + b"\x80\x60\x40" * w) * h)) + part(b"IEND", b""))
    return f


def write(text=FULL, name="Lily.txt", **changes):
    """A profile in a folder of its own; `changes` replaces lines, with _ for spaces."""
    for k, v in changes.items():
        k = k.replace("_", " ")
        text = "\n".join(f"{k}={v}" if line.startswith(k + "=") else line for line in text.split("\n"))
    f = folder("profile") / name
    f.write_text(text, encoding="utf-8", newline="\n")
    return f
