"""Which way of asking Explorer selects a file (an experiment, removed again)."""
import ctypes, subprocess, tempfile, time
from pathlib import Path
from windows import close_explorer, explorer_window, until

shell32 = ctypes.WinDLL("shell32"); ole32 = ctypes.WinDLL("ole32"); ole32.CoInitialize(None)
def official(path):
    item = ctypes.c_void_p()
    r = shell32.SHParseDisplayName(ctypes.c_wchar_p(str(path)), None, ctypes.byref(item), 0, None)
    return r, shell32.SHOpenFolderAndSelectItems(item, 0, None, 0)
def command(path): subprocess.Popen(f'explorer /select,"{path}"')
for way in (command, official):
    for folder, name in (("pd plain ", "kept.pen"), ("pd plain ", "kept, once & again.pen"), ("pd home, a & b ", "kept.pen")):
        at = Path(tempfile.mkdtemp(prefix=folder)).resolve(); (at / name).write_text("x"); (at / "a.pen").write_text("y")
        way(at / name); shown = until(lambda: explorer_window(at), 20)
        until(lambda: (explorer_window(at) or (0, ""))[1], 8)
        print("ok" if shown and explorer_window(at)[1] else "FAILED", way.__name__, at.name, name, explorer_window(at), flush=True)
        close_explorer(); time.sleep(1)
