#!/usr/bin/env python3
"""Plays the SDDM daemon for a greeter under test: agrees to the password "right", refuses every other one. No PAM, no account.

usage: stub-sddm.py SOCKET LOG [WORDS]     WORDS: what "PAM" says before it refuses
Every message of the greeter becomes a line of LOG. Restart and shutdown are only written down.
"""
import os, socket, struct, sys

NAMES = ["connect", "login", "poweroff", "reboot", "suspend", "hibernate", "hybrid-sleep"]
CAPABILITIES, SUCCEEDED, FAILED, INFORMATION = 1, 2, 3, 4


def main():
    path, log, words = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
    server = socket.socket(socket.AF_UNIX)
    server.bind(path)
    server.listen(4)
    while True:
        conn, _ = server.accept()
        if os.fork():
            conn.close()
            continue
        stream = conn.makefile("rb")

        def number():
            return struct.unpack(">I", stream.read(4))[0]

        def text():
            n = number()
            return "" if n == 0xFFFFFFFF else stream.read(n).decode("utf-16-be")

        while head := stream.read(4):
            name = NAMES[struct.unpack(">I", head)[0]]
            line = name
            if name == "connect":
                conn.sendall(struct.pack(">II", CAPABILITIES, 7))
            elif name == "login":
                text()  # the user's name stays out of the log
                password = text()
                number()  # kind of session
                line = f"login {password} {os.path.basename(text())}"
                if password == "right":
                    conn.sendall(struct.pack(">I", SUCCEEDED))
                else:
                    if words:
                        raw = words.encode("utf-16-be")
                        conn.sendall(struct.pack(">II", INFORMATION, len(raw)) + raw)
                    conn.sendall(struct.pack(">I", FAILED))
            with open(log, "a") as f:
                print(line, file=f)
        return


main()
