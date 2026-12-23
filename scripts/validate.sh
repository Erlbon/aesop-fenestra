#!/usr/bin/env bash
set -euo pipefail

export AESOP_FENESTRA_STRICT=1
if [ "$(uname -s)" = "Linux" ]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
fi

cd "$(dirname "$0")/.."
ROOT_DIR="$(pwd)"

XML_KITCHENSINK_APK="${AESOP_FENESTRA_XML_KITCHENSINK_APK:-$ROOT_DIR/test-apps/apks/xml-kitchensink-release.apk}"
COMPOSE_KITCHENSINK_APK="${AESOP_FENESTRA_COMPOSE_KITCHENSINK_APK:-$ROOT_DIR/test-apps/apks/compose-kitchensink-release.apk}"
CANVAS_ARCADE_APK="${AESOP_FENESTRA_CANVAS_ARCADE_APK:-$ROOT_DIR/test-apps/apks/canvas-arcade-release.apk}"
GLES2_QUAD_APK="${AESOP_FENESTRA_GLES2_QUAD_APK:-$ROOT_DIR/test-apps/apks/gles2-quad-release.apk}"
GLES1_CUBE_APK="${AESOP_FENESTRA_GLES1_CUBE_APK:-$ROOT_DIR/test-apps/apks/gles1-cube-release.apk}"
SMOKE_DEADLINE_SECONDS=120
RUN_CGDIFF="${AESOP_FENESTRA_VALIDATE_CGDIFF:-1}"

AESOP_FENESTRA_ENV_RESET=(
  -u AESOP_FENESTRA_TRACE
  -u AESOP_FENESTRA_DEX_TRACE
  -u AESOP_FENESTRA_PREFIX
  -u AESOP_FENESTRA_HEADLESS
  -u AESOP_FENESTRA_AUTOMATION_SCRIPT
  -u AESOP_FENESTRA_AUTOMATION_LOG
  -u AESOP_FENESTRA_AUTOMATION_INTERACTIVE
  -u AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS
  -u AESOP_FENESTRA_WINDOW_AUTOCLICK_TARGETS
  -u AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_ID
  -u AESOP_FENESTRA_WINDOW_AUTOCLICK_VIEW_IDS
  -u AESOP_FENESTRA_WINDOW_AUTOCLICK_DIALOG_BUTTON
  -u AESOP_FENESTRA_WINDOW_NATIVE_CONTROLS
  -u AESOP_FENESTRA_RENDER_DUMP_PNG
  -u AESOP_FENESTRA_RENDER_SCROLL_Y
  -u AESOP_FENESTRA_UI_DUMP
  -u AESOP_FENESTRA_MISSING_PRIMITIVE_LOG
  -u WD_CGDIFF
  -u WD_NO_JIT
  -u AESOP_FENESTRA_DEX3OAT_GRAPH
  -u AESOP_FENESTRA_DEX3OAT_JIT
  -u WD_JIT_SYNC
  -u WD_NO_AOT_CACHE
  -u WD_JIT_THRESHOLD
)

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/aesopfenestra-validate.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

fail() {
  echo "validate: FAILED — $1" >&2
  exit 1
}

echo "validate: comment citation checker self-test"
PYTHONDONTWRITEBYTECODE=1 python3 scripts/test_comment_citations.py >/dev/null || fail "comment citation checker self-test failed"

echo "validate: comment citation policy"
PYTHONDONTWRITEBYTECODE=1 python3 scripts/check_comment_citations.py --repository || fail "comment citation policy check failed"

if [ "${AESOP_FENESTRA_AUTO_BUILD_TEST_APPS:-0}" = "1" ]; then
  if [ ! -f "$XML_KITCHENSINK_APK" ] || [ ! -f "$COMPOSE_KITCHENSINK_APK" ] || [ ! -f "$CANVAS_ARCADE_APK" ] || [ ! -f "$GLES2_QUAD_APK" ] || [ ! -f "$GLES1_CUBE_APK" ]; then
    echo "validate: building missing test-apps APKs"
    scripts/build_test_apps.sh || fail "scripts/build_test_apps.sh failed"
  fi
fi

for apk in "$XML_KITCHENSINK_APK" "$COMPOSE_KITCHENSINK_APK" "$CANVAS_ARCADE_APK" "$GLES2_QUAD_APK" "$GLES1_CUBE_APK"; do
  [ -f "$apk" ] || fail "test-app APK not found: $apk (run scripts/build_test_apps.sh first, or set AESOP_FENESTRA_AUTO_BUILD_TEST_APPS=1)"
done

echo "validate: cargo fmt --check"
cargo fmt --check || fail "cargo fmt --check reported unformatted code"

echo "validate: browser page display smoke"
node --check web/app.js || fail "web/app.js has invalid JavaScript syntax"
node --check web/library_aesopfenestra.js || fail "web/library_aesopfenestra.js has invalid JavaScript syntax"
node --check scripts/test_web_runtime.mjs || fail "scripts/test_web_runtime.mjs has invalid JavaScript syntax"
node --check scripts/test_web_page.mjs || fail "scripts/test_web_page.mjs has invalid JavaScript syntax"
node scripts/test_web_page.mjs || fail "browser page display smoke failed"

echo "validate: cargo test --offline"
cargo test --offline -- --quiet || fail "test suite did not pass"

echo "validate: UI-dump differ self-test"
python3 scripts/test_diff_ui_dump.py >/dev/null || fail "scripts/diff_ui_dump.py self-test failed"

echo "validate: release build"
cargo build --release --offline || fail "release build failed"

BIN="$ROOT_DIR/target/release/aesopfenestra"

run_with_deadline() {
  local deadline="$1"
  shift
  "$@" &
  local pid=$!
  local waited=0
  while kill -0 "$pid" 2>/dev/null; do
    if [ "$waited" -ge "$deadline" ]; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
      return 124
    fi
    sleep 1
    waited=$((waited + 1))
  done
  wait "$pid"
}

run_journey_impl() {
  local strict_mode="$1"
  local cgdiff_mode="$2"
  local name="$3"
  local smoke_apk="$4"
  local journey_path="$ROOT_DIR/$5"
  local prefix="${6:-$WORK_DIR/prefix-$name}"
  local run_dir="$WORK_DIR/run-$name"
  mkdir -p "$prefix" "$run_dir"
  [ -f "$journey_path" ] || fail "journey file not found: $journey_path"

  local extra_env=()
  if [ "$strict_mode" = "best-effort" ]; then
    extra_env+=(-u AESOP_FENESTRA_STRICT)
  fi
  if [ "$cgdiff_mode" = "cgdiff" ]; then
    extra_env+=(WD_CGDIFF=1)
  fi

  local status=0
  (
    cd "$run_dir"
    run_with_deadline "$SMOKE_DEADLINE_SECONDS" \
      env "${AESOP_FENESTRA_ENV_RESET[@]}" \
      ${extra_env[@]+"${extra_env[@]}"} \
      AESOP_FENESTRA_HEADLESS=1 \
      AESOP_FENESTRA_PREFIX="$prefix" \
      AESOP_FENESTRA_AUTOMATION_SCRIPT="$journey_path" \
      AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS=0 \
      "$BIN" "$smoke_apk" >"$WORK_DIR/$name.log" 2>&1
  ) || status=$?

  if [ "$status" -ne 0 ]; then
    cat "$WORK_DIR/$name.log" >&2
    if [ "$status" -eq 124 ]; then
      fail "$name journey hung past ${SMOKE_DEADLINE_SECONDS}s and was killed"
    fi
    fail "$name journey exited nonzero"
  fi
}

verify_non_uniform_png() {
  local png_path="$1"
  python3 - "$png_path" <<'PY' || fail "rendered screenshot appears blank or invalid: $png_path"
import struct, sys, zlib

data = open(sys.argv[1], "rb").read()
assert data[:8] == b"\x89PNG\r\n\x1a\n", f"not a PNG: {sys.argv[1]}"
pos = 8
idat = bytearray()
w = h = bpp = 0
while pos < len(data):
    length, ctype = struct.unpack(">I4s", data[pos:pos + 8])
    chunk = data[pos + 8:pos + 8 + length]
    pos += 12 + length
    if ctype == b"IHDR":
        w, h, bit_depth, color_type = struct.unpack(">IIBB", chunk[:10])
        assert bit_depth == 8 and color_type in (2, 6)
        bpp = 4 if color_type == 6 else 3
    elif ctype == b"IDAT":
        idat.extend(chunk)
    elif ctype == b"IEND":
        break
assert w > 0 and h > 0
raw = zlib.decompress(bytes(idat))
stride = w * bpp
prev = bytearray(stride)
colors = set()
for row in range(h):
    base = row * (stride + 1)
    filt = raw[base]
    cur = bytearray(raw[base + 1:base + 1 + stride])
    if filt == 1:
        for i in range(bpp, stride):
            cur[i] = (cur[i] + cur[i - bpp]) & 0xFF
    elif filt == 2:
        for i in range(stride):
            cur[i] = (cur[i] + prev[i]) & 0xFF
    elif filt == 3:
        for i in range(stride):
            a = cur[i - bpp] if i >= bpp else 0
            cur[i] = (cur[i] + ((a + prev[i]) >> 1)) & 0xFF
    elif filt == 4:
        for i in range(stride):
            a = cur[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            p = a + b - c
            pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
            pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
            cur[i] = (cur[i] + pr) & 0xFF
    prev = cur
    if row % 12 == 0:
        for x in range(0, w, 12):
            colors.add(tuple(cur[x * bpp:x * bpp + 3]))
if len(colors) < 6:
    raise SystemExit(f"expected rendered graphics, found only {len(colors)} distinct sampled colors")
PY
}

run_suite() {
  local mode="$1"
  local tag="$2"

  echo "validate [$tag]: XML Kitchen Sink journey (layouts, inputs, RecyclerView, storage, loopback HTTP + relaunch)"
  local xml_prefix="$WORK_DIR/prefix-xml-$tag"
  run_journey_impl strict "$mode" "xml-smoke-$tag" "$XML_KITCHENSINK_APK" \
    "tests/journeys/dev.winedroid.xmlkitchensink/smoke.auto" "$xml_prefix"
  run_journey_impl strict "$mode" "xml-relaunch-$tag" "$XML_KITCHENSINK_APK" \
    "tests/journeys/dev.winedroid.xmlkitchensink/relaunch.auto" "$xml_prefix"

  echo "validate [$tag]: Compose Kitchen Sink journey (controls, LazyColumn, Canvas sketch, Coroutines, loopback HTTP + relaunch)"
  local compose_prefix="$WORK_DIR/prefix-compose-$tag"
  run_journey_impl strict "$mode" "compose-smoke-$tag" "$COMPOSE_KITCHENSINK_APK" \
    "tests/journeys/dev.winedroid.composekitchensink/smoke.auto" "$compose_prefix"
  run_journey_impl strict "$mode" "compose-relaunch-$tag" "$COMPOSE_KITCHENSINK_APK" \
    "tests/journeys/dev.winedroid.composekitchensink/relaunch.auto" "$compose_prefix"

  echo "validate [$tag]: Canvas Arcade journey (Play mode, Stress 200/600 sprites, audio toggle, rendered PNG check)"
  local arcade_prefix="$WORK_DIR/prefix-arcade-$tag"
  run_journey_impl strict "$mode" "arcade-smoke-$tag" "$CANVAS_ARCADE_APK" \
    "tests/journeys/dev.winedroid.canvasarcade/smoke.auto" "$arcade_prefix"
  verify_non_uniform_png "$WORK_DIR/run-arcade-smoke-$tag/arcade-play.png"
  verify_non_uniform_png "$WORK_DIR/run-arcade-smoke-$tag/arcade-stress.png"

  echo "validate [$tag]: GLES2 Quad journey (GLSurfaceView, GLSL shader, asset texture, VBO, touch + rendered PNG check)"
  local gles2_prefix="$WORK_DIR/prefix-gles2-$tag"
  run_journey_impl strict "$mode" "gles2-smoke-$tag" "$GLES2_QUAD_APK" \
    "tests/journeys/dev.winedroid.gles2quad/smoke.auto" "$gles2_prefix"
  verify_non_uniform_png "$WORK_DIR/run-gles2-smoke-$tag/gles2-initial.png"
  verify_non_uniform_png "$WORK_DIR/run-gles2-smoke-$tag/gles2-tapped.png"

  echo "validate [$tag]: GLES1 Cube journey (GL10/GL11 VBO, GLU perspective/lookAt, depth/cull, touch + rendered PNG check)"
  local gles1_prefix="$WORK_DIR/prefix-gles1-$tag"
  run_journey_impl strict "$mode" "gles1-smoke-$tag" "$GLES1_CUBE_APK" \
    "tests/journeys/dev.winedroid.gles1cube/smoke.auto" "$gles1_prefix"
  verify_non_uniform_png "$WORK_DIR/run-gles1-smoke-$tag/gles1-initial.png"
  verify_non_uniform_png "$WORK_DIR/run-gles1-smoke-$tag/gles1-tapped.png"
}

run_suite default jit
if [ "$RUN_CGDIFF" = "1" ]; then
  run_suite cgdiff cgdiff
fi

echo "validate: OK"
