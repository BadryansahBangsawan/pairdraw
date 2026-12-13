#!/usr/bin/env python3
"""Compares `pairdraw shell` in the TS original and the Rust CLI on a PTY, byte for byte.

Each scenario types into a real terminal and feeds Tab, Ctrl+C or Ctrl+D:
- Tab on a prefix (one completion),
- Tab with several matches (the list readline prints),
- Ctrl+C mid-line (the line is cleared, then a command runs),
- Ctrl+C on an empty line (a newline, then the shell leaves),
- Ctrl+D (a newline, then the shell leaves).

Usage, from the worktree root:
    python3 rust/parity/cli/pty-shell.py [--file FIXTURE] [--rust BINARY]

Both transcripts go to `rust/target/cli-pty/` (ignored), and the exit code is 1 when any scenario
differs. The terminal is 80x24 for both runs and the environment is the one `cli-rust.sh` uses.
"""
import argparse
import fcntl
import os
import pty
import re
import select
import struct
import subprocess
import sys
import termios
import time

# rustyline and Node's readline redraw a line with different terminal control sequences
# (`\r\x1b[K` against `\x1b[1G\x1b[0J`, synchronized-update toggles against none), so the raw
# streams are logged side by side while the compared transcript is the screen a terminal shows:
# the control characters both use (\r, \b, newline, cursor moves, erase-to-end, private modes)
# are replayed onto a single screen.
class Screen:
    def __init__(self):
        self.rows = [[]]
        self.row = 0
        self.col = 0

    def _row(self):
        while len(self.rows) <= self.row:
            self.rows.append([])
        return self.rows[self.row]

    def _put(self, char):
        row = self._row()
        while len(row) < self.col:
            row.append(' ')
        if self.col < len(row):
            row[self.col] = char
        else:
            row.append(char)
        self.col += 1

    def _erase_to_end(self):
        row = self._row()
        del row[self.col:]

    def feed(self, data):
        index = 0
        while index < len(data):
            char = chr(data[index])
            index += 1
            if char == '\n':
                self.row += 1
                self.col = 0
                self._row()
            elif char == '\r':
                self.col = 0
            elif char == '\b':
                self.col = max(0, self.col - 1)
            elif char == '\x07':
                continue
            elif char == '\x1b':
                if index < len(data) and chr(data[index]) == ']':
                    end = index
                    while end < len(data) and data[end] not in (7, 0x1B):
                        end += 1
                    index = end + 1
                    continue
                if index < len(data) and chr(data[index]) == '[':
                    end = index + 1
                    while end < len(data) and not (0x40 <= data[end] <= 0x7E):
                        end += 1
                    if end >= len(data):
                        break
                    params = data[index + 1:end].decode('ascii', 'replace')
                    final = chr(data[end])
                    index = end + 1
                    private = params.startswith('?')
                    value = 0
                    if params and not private:
                        head = params.split(';')[0]
                        value = int(head) if head.isdigit() else 0
                    if private:
                        continue
                    if final == 'G':
                        self.col = max(0, (value or 1) - 1)
                    elif final == 'C':
                        self.col += value or 1
                    elif final == 'D':
                        self.col = max(0, self.col - (value or 1))
                    elif final == 'K':
                        self._erase_to_end()
                    elif final == 'J':
                        self._erase_to_end()
                        del self.rows[self.row + 1:]
                    continue
                index += 1
            else:
                self._put(char)

    def text(self):
        return '\n'.join(''.join(row).rstrip() for row in self.rows)


def visible(data):
    screen = Screen()
    screen.feed(data)
    return screen.text().encode()

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
OUT_DIR = os.path.join(ROOT, 'rust', 'target', 'cli-pty')

SCENARIOS = [
    ('tab-prefix', [(b'hel', 0.4), (b'\t', 0.6), (b'\x15', 0.2), (b'exit()', 0.2), (b'\r', 0.8)]),
    ('tab-several', [(b'to', 0.4), (b'\t', 0.8), (b'\x15', 0.2), (b'exit()', 0.2), (b'\r', 0.8)]),
    ('ctrl-c-mid-line', [(b'abc', 0.4), (b'\x03', 0.5), (b'exit()', 0.2), (b'\r', 0.8)]),
    ('ctrl-c-empty', [(b'\x03', 0.8)]),
    ('ctrl-d', [(b'\x04', 0.8)]),
]


def run(cmd, prompt, steps, timeout=20.0):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 24, 80, 0, 0))
    env = dict(os.environ)
    # Bun prefixes `console.log` under CI, and the recording ran without it.
    env.pop('CI', None)
    env.update(
        {
            'TERM': 'xterm-256color',
            'NO_COLOR': '1',
            'PAIRDRAW_MCP_DISCOVERY_PATH': '/nonexistent/pairdraw-pty/mcp.json',
            'PAIRDRAW_MCP_SOCKET': '/nonexistent/pairdraw-pty/mcp.sock',
        }
    )
    process = subprocess.Popen(
        cmd,
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env=env,
        start_new_session=True,
        close_fds=True,
    )
    os.close(slave)
    output = bytearray()

    def drain(seconds):
        end = time.time() + seconds
        while time.time() < end:
            ready, _, _ = select.select([master], [], [], 0.05)
            if not ready:
                continue
            try:
                chunk = os.read(master, 65536)
            except OSError:
                return False
            if not chunk:
                return False
            output.extend(chunk)
        return True

    # The first key goes in only once the shell has printed its prompt, so neither side reads
    # it before readline's raw mode is on.
    def wait_for_prompt():
        end = time.time() + 60.0
        while time.time() < end:
            if bytes(output).endswith(prompt):
                return True
            ready, _, _ = select.select([master], [], [], 0.1)
            if not ready:
                continue
            try:
                chunk = os.read(master, 65536)
            except OSError:
                return False
            if not chunk:
                return False
            output.extend(chunk)
        return False

    wait_for_prompt()
    for data, pause in steps:
        os.write(master, data)
        if not drain(pause):
            break
    deadline = time.time() + timeout
    while time.time() < deadline:
        ready, _, _ = select.select([master], [], [], 0.1)
        if not ready:
            if process.poll() is not None:
                drain(0.2)
                break
            continue
        try:
            chunk = os.read(master, 65536)
        except OSError:
            break
        if not chunk:
            break
        output.extend(chunk)
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
    os.close(master)
    return bytes(output)


def show_difference(name, expected, actual):
    limit = min(len(expected), len(actual))
    index = next((i for i in range(limit) if expected[i] != actual[i]), limit)
    print(f'{name}: differ at byte {index}')
    print(f'  TS:   {expected[max(0, index - 40):index + 80]!r}')
    print(f'  Rust: {actual[max(0, index - 40):index + 80]!r}')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--file', default='rust/parity/fixtures/slots.fig')
    parser.add_argument('--rust', default=os.environ.get('PAIRDRAW_RUST_BIN', 'rust/target/cli/release/pairdraw'))
    parser.add_argument('--only', default=None)
    options = parser.parse_args()
    os.makedirs(OUT_DIR, exist_ok=True)
    ts = ['sh', 'rust/parity/ts-cli.sh', 'shell', options.file]
    rust = [options.rust, 'shell', options.file]
    failures = 0
    prompt = f"{os.path.basename(options.file)}> ".encode()
    for name, steps in SCENARIOS:
        if options.only and name != options.only:
            continue
        expected = run(ts, prompt, steps)
        actual = run(rust, prompt, steps)
        with open(os.path.join(OUT_DIR, f'{name}.ts.bin'), 'wb') as log:
            log.write(expected)
        with open(os.path.join(OUT_DIR, f'{name}.rust.bin'), 'wb') as log:
            log.write(actual)
        shown_ts, shown_rust = visible(expected), visible(actual)
        if shown_ts == shown_rust:
            print(f'pass  {name} ({len(expected)} raw bytes, {len(shown_ts)} shown)')
        else:
            failures += 1
            show_difference(name + ' (shown)', shown_ts, shown_rust)
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
