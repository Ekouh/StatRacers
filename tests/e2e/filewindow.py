"""Answers the real Windows file windows of the program, through the same messages a keyboard would cause."""
import ctypes, time
from ctypes import wintypes as w

user = ctypes.WinDLL("user32", use_last_error=True)
EACH = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
user.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, ctypes.c_void_p]
user.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
user.EnumChildWindows.argtypes = [w.HWND, EACH, w.LPARAM]
user.GetDlgItem.argtypes, user.GetDlgItem.restype = [w.HWND, ctypes.c_int], w.HWND
SETTEXT, GETTEXT, CLICK, CLOSE, COMMAND, PRESS = 0x0C, 0x0D, 0xF5, 0x10, 0x111, 0x466


def _class(h):
    b = ctypes.create_unicode_buffer(80)
    user.GetClassNameW(h, b, 80)
    return b.value


def _text(h):
    b = ctypes.create_unicode_buffer(1024)
    user.SendMessageW(h, GETTEXT, 1024, b)
    return b.value


def _windows(pid):
    found = []

    def one(h, _):
        owner = w.DWORD()
        user.GetWindowThreadProcessId(h, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(h):
            found.append(h)
        return True

    user.EnumWindows(EACH(one), 0)
    return found


def _children(h):
    found = []
    user.EnumChildWindows(h, EACH(lambda c, _: found.append(c) or True), 0)
    return found


def dialog(pid, seconds=10):
    """The open file window or message box of the program."""
    end = time.time() + seconds
    while time.time() < end:
        for h in _windows(pid):
            if _class(h) == "#32770":
                return h
        time.sleep(0.05)
    raise TimeoutError("no file window opened")


def _name_box(h, seconds=8):
    end = time.time() + seconds
    while time.time() < end:
        for c in _children(h):
            if _class(c) == "Edit" and user.IsWindowVisible(c) and _class(user.GetParent(c)) == "ComboBox":
                return c
        time.sleep(0.05)
    raise TimeoutError("the file window has no name box")


def gone(h, seconds=8):
    end = time.time() + seconds
    while time.time() < end:
        if not user.IsWindow(h) or not user.IsWindowVisible(h):
            return True
        time.sleep(0.05)
    return False


def suggested(pid):
    """The file name that the window offers."""
    box = _name_box(dialog(pid))
    time.sleep(0.4)
    return _text(box)


def choose(pid, path):
    """Types a path and presses Open or Save."""
    h = dialog(pid)
    box = _name_box(h)
    time.sleep(0.4)
    b = ctypes.create_unicode_buffer(str(path))
    for _ in range(20):
        user.SendMessageW(box, SETTEXT, 0, b)
        if _text(box) == str(path):
            break
        time.sleep(0.05)
    user.PostMessageW(user.GetDlgItem(h, 1), CLICK, 0, 0)
    return h


def press(h, button):
    """Presses a button of a simple message box: 1 OK, 6 Yes, 7 No."""
    # a message with nothing but OK numbers that button like Cancel
    user.PostMessageW(h, COMMAND, button if user.GetDlgItem(h, button) else 2, 0)
    assert gone(h), "the message did not close"


def cancel(pid):
    h = dialog(pid)
    time.sleep(0.3)
    user.PostMessageW(h, PRESS, 7, 0)  # "No", when the window is the question whether to replace a file
    user.PostMessageW(h, CLOSE, 0, 0)
    assert gone(h), "the file window did not close"


def main_window(pid):
    """The program's own window. It comes up a moment after the interface is ready."""
    end = time.time() + 8
    while time.time() < end:
        for h in _windows(pid):
            if _class(h) != "#32770" and user.GetWindowTextLengthW(h):
                return h
        time.sleep(0.05)
    raise TimeoutError("the window did not come up")


def press_f5(pid):
    """F5 as Windows sends it. Keys sent through the debugging port never reach the browser's own shortcuts."""
    page = next(h for h in _children(main_window(pid)) if _class(h) == "Chrome_RenderWidgetHostHWND")
    user.PostMessageW(page, 0x100, 0x74, 1 | 0x3F << 16)
    user.PostMessageW(page, 0x101, 0x74, (0xC0000001 | 0x3F << 16) - (1 << 32))


def ask_to_close(pid):
    """What the X, Alt+F4 and the taskbar send."""
    user.PostMessageW(main_window(pid), CLOSE, 0, 0)
