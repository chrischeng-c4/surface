"""Run a program in a terminal of its own, and close that terminal.

Usage: python3 scripts/lib/hangup.py <program> [argument...]

The terminal closes when the standard input of this script ends, as when
somebody closes the window. The system then sends SIGHUP to the program, and
each later write of the program fails. The last line of the output says how the
program ended: `ended with <code>`, or `ended by signal <number>`.
"""

import os
import pty
import select
import sys

pid, terminal = pty.fork()
if pid == 0:
    os.execvp(sys.argv[1], sys.argv[1:])
while True:
    ready, _, _ = select.select([0, terminal], [], [])
    if terminal in ready:
        # Read it, so that the program does not wait for a full terminal.
        try:
            text = os.read(terminal, 4096)
        except OSError:
            text = b""
        if not text:
            break
        os.write(1, text)
    if 0 in ready and not os.read(0, 4096):
        break
os.close(terminal)
_, status = os.waitpid(pid, 0)
if os.WIFSIGNALED(status):
    end = f"ended by signal {os.WTERMSIG(status)}"
else:
    end = f"ended with {os.WEXITSTATUS(status)}"
os.write(1, f"\n{end}\n".encode())
