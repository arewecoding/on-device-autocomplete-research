"""Dependency-light localhost server for the next-word playground."""

from __future__ import annotations

import argparse
import json
import threading
import urllib.request
import webbrowser
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from predictor import LocalPredictor


APP_DIR = Path(__file__).resolve().parent
PROJECT_DIR = APP_DIR.parent
STATIC_DIR = APP_DIR / "static"
DEFAULT_BUNDLE = PROJECT_DIR / "artifacts" / "test_2" / "local_eval_bundle"


class PlaygroundHandler(BaseHTTPRequestHandler):
    predictor: LocalPredictor
    inference_lock = threading.Lock()

    def log_message(self, format: str, *args) -> None:
        print(f"[{self.log_date_time_string()}] {format % args}")

    def _send_bytes(self, content: bytes, content_type: str, status: int = 200) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(content)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(content)

    def _send_json(self, payload: dict, status: int = 200) -> None:
        self._send_bytes(
            json.dumps(payload, ensure_ascii=False).encode("utf-8"),
            "application/json; charset=utf-8",
            status,
        )

    def do_GET(self) -> None:
        routes = {
            "/": ("index.html", "text/html; charset=utf-8"),
            "/app.js": ("app.js", "text/javascript; charset=utf-8"),
            "/styles.css": ("styles.css", "text/css; charset=utf-8"),
        }
        if self.path == "/api/health":
            self._send_json(
                {"status": "ready", "local_only": True, "model": self.predictor.metadata}
            )
            return
        route = routes.get(self.path)
        if route is None:
            self._send_json({"error": "Not found"}, HTTPStatus.NOT_FOUND)
            return
        filename, content_type = route
        self._send_bytes((STATIC_DIR / filename).read_bytes(), content_type)

    def do_POST(self) -> None:
        if self.path != "/api/suggest":
            self._send_json({"error": "Not found"}, HTTPStatus.NOT_FOUND)
            return
        try:
            content_length = int(self.headers.get("Content-Length", "0"))
            if content_length <= 0 or content_length > 64_000:
                raise ValueError("Request must be between 1 byte and 64 KB")
            payload = json.loads(self.rfile.read(content_length).decode("utf-8"))
            text = payload.get("text", "")
            if not isinstance(text, str):
                raise ValueError("text must be a string")
            if len(text) > 20_000:
                raise ValueError("Text is limited to 20,000 characters")
            with self.inference_lock:
                result = self.predictor.predict(
                    text,
                    mode=payload.get("mode", "lstm"),
                    max_words=payload.get("max_words", 1),
                    top_n=5,
                )
            self._send_json(result)
        except (ValueError, TypeError, json.JSONDecodeError) as error:
            self._send_json({"error": str(error)}, HTTPStatus.BAD_REQUEST)
        except Exception as error:
            print(f"Prediction failed: {error!r}")
            self._send_json(
                {"error": "Prediction failed; check the local server window."},
                HTTPStatus.INTERNAL_SERVER_ERROR,
            )


def make_server(predictor: LocalPredictor, port: int) -> ThreadingHTTPServer:
    PlaygroundHandler.predictor = predictor
    return ThreadingHTTPServer(("127.0.0.1", port), PlaygroundHandler)


def run_self_test(predictor: LocalPredictor) -> None:
    server = make_server(predictor, 0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{server.server_port}"
    try:
        with urllib.request.urlopen(f"{url}/api/health", timeout=10) as response:
            health = json.load(response)
        request = urllib.request.Request(
            f"{url}/api/suggest",
            data=json.dumps(
                {"text": "The main problem is", "mode": "lstm", "max_words": 1}
            ).encode("utf-8"),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            prediction = json.load(response)
        assert health["status"] == "ready"
        assert prediction["candidates"]
        print("Self-test passed:", prediction["suggestion"])
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


def main() -> None:
    parser = argparse.ArgumentParser(description="Run the local LSTM playground")
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--bundle", type=Path, default=DEFAULT_BUNDLE)
    parser.add_argument("--no-browser", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    print("Loading the local model bundle…")
    predictor = LocalPredictor(args.bundle)
    print(f"Loaded {predictor.parameter_count:,} parameters on CPU.")
    if args.self_test:
        run_self_test(predictor)
        return

    server = make_server(predictor, args.port)
    url = f"http://127.0.0.1:{server.server_port}"
    print(f"Local playground: {url}")
    print("Your text stays on this computer. Press Ctrl+C to stop.")
    if not args.no_browser:
        threading.Timer(0.5, lambda: webbrowser.open(url)).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nStopping local playground.")
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
