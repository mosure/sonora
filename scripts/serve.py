#!/usr/bin/env python3
"""Loopback-only preview of dist, with on-demand HTTP compression."""
import gzip
from functools import lru_cache
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
import sys
from urllib.parse import urlsplit

DIST = Path(__file__).resolve().parents[1] / "dist"
COMPRESS = {"/piano_bg.wasm", "/piano_engine.wasm", "/piano.js"}


@lru_cache(maxsize=len(COMPRESS))
def compress(path, modified_ns):
    return gzip.compress(path.read_bytes(), compresslevel=6, mtime=0)


def accepts_gzip(header):
    for item in header.lower().split(","):
        coding, _, quality = item.strip().partition(";")
        if coding.strip() == "gzip":
            try:
                return not quality or float(quality.partition("=")[2]) > 0
            except ValueError:
                return False
    return False


class Preview(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(DIST), **kwargs)

    def end_headers(self):
        self.send_header("Vary", "Accept-Encoding")
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def send_head(self):
        path = urlsplit(self.path).path
        if path in COMPRESS and accepts_gzip(self.headers.get("Accept-Encoding", "")):
            file = DIST / path[1:]
            if file.is_file():
                body = compress(file, file.stat().st_mtime_ns)
                mime = "application/wasm" if file.suffix == ".wasm" else "text/javascript"
                self.send_response(200)
                self.send_header("Content-Type", mime)
                self.send_header("Content-Encoding", "gzip")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                return BytesIO(body)
        return super().send_head()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8080
    with ThreadingHTTPServer(("127.0.0.1", port), Preview) as server:
        print(f"Open http://localhost:{server.server_port}/", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
