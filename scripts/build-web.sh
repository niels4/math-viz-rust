#!/usr/bin/env bash
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
EMSDK_SRC="/opt/dev/agent/src/sdl3-lab/vendor/emsdk"
EMSDK_DIR="$REPO/vendor/emsdk"

export CARGO_TARGET_DIR="$REPO/target-web"
export EM_CACHE="$CARGO_TARGET_DIR/emcache"
mkdir -p "$EM_CACHE"

if [ ! -d "$EMSDK_DIR" ]; then
  echo "APFS-cloning emsdk from $EMSDK_SRC to $EMSDK_DIR..."
  mkdir -p "$REPO/vendor"
  cp -cR "$EMSDK_SRC" "$EMSDK_DIR"
  touch "$EMSDK_DIR/.emscripten"
fi

# shellcheck disable=SC1091
source "$EMSDK_DIR/emsdk_env.sh"

export EM_CACHE="$CARGO_TARGET_DIR/emcache"
mkdir -p "$EM_CACHE"

cd "$REPO"
cargo build --release --target wasm32-unknown-emscripten --bin math-viz-rust

REL_DIR="$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release"
DIST_DIR="$REPO/docs"
rm -rf "$DIST_DIR"
mkdir -p "$DIST_DIR"

cp "$REPO/web/index.html" "$DIST_DIR/index.html"
cp "$REPO/web/favicon.svg" "$DIST_DIR/favicon.svg"
cp "$REPO/web/apple-touch-icon.png" "$DIST_DIR/apple-touch-icon.png"
: > "$DIST_DIR/.nojekyll"
cp "$REL_DIR/math-viz-rust.js" "$DIST_DIR/math-viz-rust.js"
if [ -f "$REL_DIR/math_viz_rust.wasm" ]; then
  cp "$REL_DIR/math_viz_rust.wasm" "$DIST_DIR/math_viz_rust.wasm"
else
  cp "$REL_DIR/math-viz-rust.wasm" "$DIST_DIR/math-viz-rust.wasm"
fi

echo "Assembled $DIST_DIR:"
ls -lh "$DIST_DIR"

if [ "${1:-}" = "--verify" ]; then
  OUT_DIR="/opt/dev/tmp/math-viz-rust"
  mkdir -p "$OUT_DIR"

  PORT_FILE="$(mktemp)"
  SERVER_PID=""
  cleanup() {
    if [ -n "$SERVER_PID" ]; then
      kill "$SERVER_PID" 2>/dev/null || true
      wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -f "$PORT_FILE"
  }
  trap cleanup EXIT

  python3 - "$DIST_DIR" "$PORT_FILE" <<'PY' &
import functools, http.server, socketserver, sys
dist_dir, port_file = sys.argv[1], sys.argv[2]
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=dist_dir)
class QuietServer(socketserver.TCPServer):
    allow_reuse_address = True
with QuietServer(("127.0.0.1", 0), handler) as httpd:
    with open(port_file, "w") as f:
        f.write(str(httpd.server_address[1]))
    httpd.serve_forever()
PY
  SERVER_PID=$!

  for _ in $(seq 1 50); do
    if [ -s "$PORT_FILE" ]; then
      break
    fi
    sleep 0.1
  done
  PORT="$(cat "$PORT_FILE")"
  if [ -z "$PORT" ]; then
    echo "Failed to start local HTTP server" >&2
    exit 1
  fi
  echo "Serving $DIST_DIR on http://127.0.0.1:$PORT/"

  NODE_PATH=/opt/dev/agent/src/vg-showdown/tools/node_modules node - "$PORT" "$OUT_DIR" <<'JS'
const path = require("path");
const { chromium } = require("playwright");

const port = process.argv[2];
const outDir = process.argv[3];

async function waitForNonBlankCanvas(page) {
  await page.waitForSelector("#canvas", { timeout: 30000 });
  const ok = await page.waitForFunction(
    async () => {
      const c = document.getElementById("canvas");
      if (!c || c.width === 0 || c.height === 0) return false;
      for (let i = 0; i < 6; i++) {
        await new Promise((r) => requestAnimationFrame(r));
      }
      const gl = c.getContext("webgl2");
      if (!gl) return true;
      const px = new Uint8Array(4 * 16);
      const pts = [
        [0.5, 0.5], [0.25, 0.25], [0.75, 0.25], [0.25, 0.75],
        [0.75, 0.75], [0.5, 0.1], [0.5, 0.9], [0.1, 0.5],
      ];
      let first = null;
      let varied = false;
      for (const [fx, fy] of pts) {
        const x = Math.min(gl.drawingBufferWidth - 1, Math.max(0, Math.floor(gl.drawingBufferWidth * fx)));
        const y = Math.min(gl.drawingBufferHeight - 1, Math.max(0, Math.floor(gl.drawingBufferHeight * fy)));
        gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const key = `${px[0]},${px[1]},${px[2]},${px[3]}`;
        if (first === null) first = key;
        else if (key !== first) varied = true;
      }
      return varied;
    },
    null,
    { timeout: 30000 }
  );
  // Let a couple more rAF ticks settle.
  await page.evaluate(
    () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())))
  );
  return ok;
}

(async () => {
  const browser = await chromium.launch({
    headless: true,
    args: ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist"],
  });
  const consoleErrors = [];
  const pageErrors = [];

  try {
    const context = await browser.newContext({
      viewport: { width: 1280, height: 800 },
      deviceScaleFactor: 2,
      colorScheme: "dark",
    });
    const page = await context.newPage();
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });
    page.on("pageerror", (err) => {
      pageErrors.push(String(err));
    });

    const shots = [
      { url: `http://127.0.0.1:${port}/#`, file: path.join(outDir, "web-welcome.png") },
      {
        url: `http://127.0.0.1:${port}/#function-viewer?func=x3&a=0.4&b=1.5&h=-1&k=1.5&p=2`,
        file: path.join(outDir, "web-fv-dark.png"),
      },
    ];

    for (const s of shots) {
      await page.goto(s.url, { waitUntil: "domcontentloaded", timeout: 30000 });
      await waitForNonBlankCanvas(page);
      await page.screenshot({ path: s.file });
      console.log(`Captured ${s.file} from ${s.url}`);
    }
  } finally {
    await browser.close();
  }

  console.log(`console.error count: ${consoleErrors.length}`);
  if (consoleErrors.length) console.log(consoleErrors.join("\n"));
  console.log(`pageerror count: ${pageErrors.length}`);
  if (pageErrors.length) console.log(pageErrors.join("\n"));

  if (consoleErrors.length > 0 || pageErrors.length > 0) {
    process.exit(1);
  }
})();
JS
fi
