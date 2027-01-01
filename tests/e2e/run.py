"""Runs the workflow tests against the real program, several classes at a time.
   python tests/e2e/run.py            all tests
   python tests/e2e/run.py Typing     only classes or tests whose name contains the word
The program is the newest build, or the one named in STATRACERS_EXE. File windows open and close by themselves:
leave the mouse and keyboard alone for the minute this takes."""
import os, re, subprocess, sys, time, unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
words = sys.argv[1:]


def classes():
    """Every test class as file.Class, the slowest first so that the end is not one long wait."""
    found = {}
    for suite in unittest.defaultTestLoader.discover(str(HERE)):
        for one in suite:
            for t in getattr(one, "_tests", []):
                found.setdefault(f"{type(t).__module__}.{type(t).__name__}", []).append(t._testMethodName)
    # a file that cannot be loaded would otherwise go missing without a word
    if unittest.defaultTestLoader.errors:
        sys.exit("\n".join(unittest.defaultTestLoader.errors))
    slow = lambda name: 0 if any(w in name for w in ("Export", "Sizes", "test_files")) else 1
    return sorted((c for c, tests in found.items() if not words or any(w.lower() in f"{c} {' '.join(tests)}".lower() for w in words)), key=slow)


def run(name):
    began = time.time()
    r = subprocess.run([sys.executable, "-m", "unittest", "-v", name], cwd=HERE, capture_output=True, text=True, encoding="utf-8", errors="replace", env=dict(os.environ, PYTHONIOENCODING="utf-8"))
    return name, r.returncode, r.stderr, time.time() - began


began, bad, count, left_out = time.time(), 0, 0, 0
sys.stdout.reconfigure(encoding="utf-8")
with ThreadPoolExecutor(max(2, min(5, (os.cpu_count() or 4) // 3))) as pool:
    for name, code, out, took in pool.map(run, classes()):
        n = int((re.search(r"Ran (\d+) test", out) or [0, 0])[1])
        skipped = re.findall(r"^(\w+) .*skipped '(.*)'$", out, re.M)
        count += n - len(skipped)
        left_out += len(skipped)
        print(f"{'FAIL' if code else 'ok  ' if n > len(skipped) else 'NONE'} {name}: {n - len(skipped)} tests in {took:.0f} s")
        for test, why in skipped:
            print(f"     not run: {test} ({why})")
        if code:
            bad += 1
            print("\n".join("     " + line for line in out.splitlines() if line.strip() and not line.endswith("ok") and not line.startswith(("Traceback", "---", "===")) and "~~~" not in line))
print(f"{count} tests run, {left_out} not run, {bad} classes with failures, {time.time() - began:.0f} s")
# a word that fits no test is a mistake, not a success
sys.exit(bool(bad) or not count)
