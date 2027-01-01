"""StatRacers-Updater.exe against a real program. The old one is STATRACERS_OLD when set, else a copy of the current build."""
import ctypes, os, shutil, subprocess, tempfile, time, unittest
from pathlib import Path
import filewindow as fw
from driver import NOBODY, find_program, settled

UPDATER = find_program().with_name("StatRacers-Updater.exe")
OLD = Path(os.environ.get("STATRACERS_OLD") or find_program())
kernel = ctypes.WinDLL("kernel32")
kernel.OpenProcess.restype = fw.w.HANDLE


def text_of(h):
    return " ".join(fw._text(c) for c in fw._children(h) if fw._class(c) == "Static")


def windows_from(folder):
    """Main windows of programs that were started from this folder: [(window, process)]."""
    found = []

    def one(h, _):
        pid, n, path = fw.w.DWORD(), fw.w.DWORD(1024), ctypes.create_unicode_buffer(1024)
        fw.user.GetWindowThreadProcessId(h, ctypes.byref(pid))
        if fw.user.IsWindowVisible(h) and fw._class(h) != "#32770":
            p = kernel.OpenProcess(0x1000, False, pid)
            if p and kernel.QueryFullProcessImageNameW(fw.w.HANDLE(p), 0, path, ctypes.byref(n)) and Path(path.value).parent == folder and fw._text(h).startswith("StatRacers"):
                found.append((h, pid.value))
            kernel.CloseHandle(fw.w.HANDLE(p))
        return True

    fw.user.EnumWindows(fw.EACH(one), 0)
    return found


def wait(f, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        v = f()
        if v:
            return v
        time.sleep(0.1)
    raise TimeoutError


@unittest.skipUnless(UPDATER.exists(), "the updater is not built")
class Updater(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="statracers-update-")).resolve()
        self.env = dict(os.environ, APPDATA=str(self.folder / "Roaming"), LOCALAPPDATA=str(self.folder / "Local"), STATRACERS_STANDIN=NOBODY)
        settled(self.folder / "Roaming")
        shutil.copy(UPDATER, self.folder)
        self.started = []

    def start(self, program):
        self.started.append(subprocess.Popen([str(program)], cwd=self.folder, env=self.env))
        return self.started[-1]

    def tearDown(self):
        for p in self.started:
            if p.poll() is None:
                p.kill()
        for _ in range(100):
            # the program that the updater opened may only now be coming up
            for h, _ in windows_from(self.folder):
                fw.user.PostMessageW(h, fw.CLOSE, 0, 0)
            shutil.rmtree(self.folder, ignore_errors=True)
            if not self.folder.exists():
                break
            time.sleep(0.1)

    def test_an_open_program_is_updated_after_closing_it(self):
        program = self.folder / "StatRacers.exe"
        shutil.copy(OLD, program)
        old = self.start(program)
        wait(lambda: windows_from(self.folder))
        u = self.start(self.folder / UPDATER.name)
        asked = fw.dialog(u.pid)
        self.assertIn("still open", text_of(asked))
        self.assertEqual(program.read_bytes(), OLD.read_bytes())
        time.sleep(0.5)
        old.kill()
        old.wait(10)
        fw.press(asked, 1)
        done = fw.dialog(u.pid)
        self.assertIn("Updated to StatRacers 2", text_of(done))
        fw.press(done, 1)
        u.wait(10)
        self.assertEqual(program.read_bytes(), find_program().read_bytes())
        self.assertEqual((self.folder / "StatRacers.old.exe").read_bytes(), OLD.read_bytes())
        wait(lambda: windows_from(self.folder))  # the new program opened

    def test_another_program_is_refused(self):
        other = self.folder / "game.exe"
        shutil.copy(Path(os.environ["SystemRoot"]) / "System32/where.exe", other)
        before = other.read_bytes()
        u = self.start(self.folder / UPDATER.name)
        fw.press(fw.dialog(u.pid), 1)
        time.sleep(0.5)
        fw.choose(u.pid, other)
        said = wait(lambda: next((h for h in fw._windows(u.pid) if fw._class(h) == "#32770" and "not StatRacers" in text_of(h)), None))
        fw.press(said, 1)
        u.wait(10)
        self.assertEqual(other.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
