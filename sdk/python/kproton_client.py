#!/usr/bin/env python3
"""Minimal kprotond client (Python 3.8+, standard library only).

Protocol: one JSON object per line over the Unix socket
$XDG_RUNTIME_DIR/kproton/kprotond.sock. See documentation/ipc-protocol.md and
documentation/schemas/ipc-request.schema.json.
"""
import itertools
import json
import os
import socket
import sys

PROTOCOL_VERSION = 1


class KProtonError(Exception):
    def __init__(self, code, message):
        super().__init__(f"{code}: {message}")
        self.code = code


class Client:
    def __init__(self, path=None, timeout=30.0):
        if path is None:
            rt = os.environ.get("XDG_RUNTIME_DIR")
            if not rt:
                raise RuntimeError("XDG_RUNTIME_DIR is not set")
            path = os.path.join(rt, "kproton", "kprotond.sock")
        self._sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self._sock.settimeout(timeout)
        self._sock.connect(path)
        self._file = self._sock.makefile("rwb")
        self._ids = itertools.count(1)

    def call(self, method, **params):
        req = {"v": PROTOCOL_VERSION, "id": next(self._ids), "method": method}
        if params:
            req["params"] = params
        self._file.write(json.dumps(req).encode() + b"\n")
        self._file.flush()
        line = self._file.readline()
        if not line:
            raise ConnectionError("kprotond closed the connection")
        resp = json.loads(line)
        if resp.get("id") != req["id"]:
            raise KProtonError("protocol", "response id mismatch")
        if "error" in resp:
            raise KProtonError(resp["error"]["code"], resp["error"]["message"])
        return resp["ok"]["result"]

    def close(self):
        self._file.close()
        self._sock.close()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


if __name__ == "__main__":
    method = sys.argv[1] if len(sys.argv) > 1 else "ping"
    params = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
    with Client() as c:
        print(json.dumps(c.call(method, **params), indent=2))
