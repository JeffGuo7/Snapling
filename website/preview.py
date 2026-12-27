"""Local-only site preview with byte ranges for the film's chapter links."""
from contextlib import contextmanager
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import threading

SITE = Path(__file__).resolve().parents[1] / "target" / "website"


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(SITE), **kwargs)

    def log_message(self, *args):
        pass

    def do_GET(self):
        try:
            self.respond()
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass  # The player stopped or started a different range.

    def respond(self):
        movie = re.fullmatch(r"/media/((?:zh|en|ja|ko)(?:-lite)?)\.mp4", self.path)
        match = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        if not movie or not match:
            super().do_GET()
            return
        media = SITE / "media" / (movie[1] + ".mp4")
        size = media.stat().st_size
        start = int(match[1])
        end = min(int(match[2] or size - 1), size - 1)
        if start > end:
            self.send_error(416)
            return
        self.send_response(206)
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Type", "video/mp4")
        self.send_header("Content-Length", str(end - start + 1))
        self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.end_headers()
        with media.open("rb") as f:
            f.seek(start)
            self.wfile.write(f.read(end - start + 1))


@contextmanager
def serve():
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/"
        finally:
            server.shutdown()
            worker.join(5)


if __name__ == "__main__":
    if not (SITE / "index.html").exists():
        raise SystemExit("Run python website/build.py first.")
    with ThreadingHTTPServer(("127.0.0.1", 8740), Handler) as httpd:
        print("Preview at http://127.0.0.1:8740/")
        try:
            httpd.serve_forever()
        except KeyboardInterrupt:
            pass
