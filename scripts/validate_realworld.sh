#!/usr/bin/env bash
set -euo pipefail

export AESOP_FENESTRA_STRICT=1
if [ "$(uname -s)" = "Linux" ]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
fi

cd "$(dirname "$0")/.."
ROOT_DIR="$(pwd)"

WEATHER_APK="${AESOP_FENESTRA_WEATHER_APK:-$HOME/apks/app.weatheroverview_1.apk}"
OPENCALC_APK="${AESOP_FENESTRA_OPENCALC_APK:-$HOME/apks/com.darkempire78.opencalculator_53.apk}"
CANDLE_APK="${AESOP_FENESTRA_CANDLE_APK:-$HOME/apks/com.elasticrock.candle_14.apk}"
MEDTIMER_APK="${AESOP_FENESTRA_MEDTIMER_APK:-$HOME/apks/com.exner.tools.meditationtimer_11.apk}"
CURRENCY_APK="${AESOP_FENESTRA_CURRENCY_APK:-$HOME/apks/org.billthefarmer.currency_158.apk}"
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

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/aesopfenestra-validate-realworld.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

fail() {
  echo "validate_realworld: FAILED — $1" >&2
  exit 1
}

for apk in "$WEATHER_APK" "$OPENCALC_APK" "$CANDLE_APK" "$MEDTIMER_APK" "$CURRENCY_APK"; do
  [ -f "$apk" ] || fail "real-world APK not found: $apk (override with AESOP_FENESTRA_WEATHER_APK / AESOP_FENESTRA_OPENCALC_APK / AESOP_FENESTRA_CANDLE_APK / AESOP_FENESTRA_MEDTIMER_APK / AESOP_FENESTRA_CURRENCY_APK)"
done

echo "validate_realworld: release build"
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

verify_candle_pngs() {
  local before_png="$1"
  local after_png="$2"
  python3 - "$before_png" "$after_png" <<'PY' || fail "Candle color did not change after adjusting sliders"
import struct, sys, zlib

def read_rgb(path, x, y):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"not a PNG: {path}"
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
    raw = zlib.decompress(bytes(idat))
    stride = w * bpp
    prev = bytearray(stride)
    for row in range(y + 1):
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
    return tuple(prev[x * bpp:x * bpp + 3])

before = read_rgb(sys.argv[1], 210, 150)
after = read_rgb(sys.argv[2], 210, 150)
if min(before) < 245:
    raise SystemExit(f"expected initial Candle background to be white, got {before}")
if max(after) - min(after) < 50:
    raise SystemExit(f"expected Candle background to change to a chromatic color, got before={before} after={after}")
PY
}

run_suite() {
  local mode="$1"
  local tag="$2"

  echo "validate_realworld [$tag]: Weather Overview journey (switch to Fahrenheit and persist across restart)"
  local weather_prefix="$WORK_DIR/prefix-weather-$tag"
  run_journey_impl best-effort "$mode" "weather-set-$tag" "$WEATHER_APK" \
    "tests/journeys/app.weatheroverview/fahrenheit-set.auto" "$weather_prefix"
  run_journey_impl best-effort "$mode" "weather-reopen-$tag" "$WEATHER_APK" \
    "tests/journeys/app.weatheroverview/fahrenheit-reopen.auto" "$weather_prefix"

  echo "validate_realworld [$tag]: Meditation Timer journey (start/stop timer + create and relaunch)"
  local med_prefix="$WORK_DIR/prefix-med-$tag"
  run_journey_impl best-effort "$mode" "med-timer-$tag" "$MEDTIMER_APK" \
    "tests/journeys/com.exner.tools.meditationtimer/timer-start-stop.auto" "$med_prefix"
  run_journey_impl best-effort "$mode" "med-create-$tag" "$MEDTIMER_APK" \
    "tests/journeys/com.exner.tools.meditationtimer/create-step1.auto" "$med_prefix"
  run_journey_impl best-effort "$mode" "med-relaunch-$tag" "$MEDTIMER_APK" \
    "tests/journeys/com.exner.tools.meditationtimer/create-relaunch.auto" "$med_prefix"

  echo "validate_realworld [$tag]: Candle journey (color sliders + relaunch)"
  local candle_prefix="$WORK_DIR/prefix-candle-$tag"
  run_journey_impl best-effort "$mode" "candle-sliders-$tag" "$CANDLE_APK" \
    "tests/journeys/com.elasticrock.candle/color-sliders.auto" "$candle_prefix"
  verify_candle_pngs \
    "$WORK_DIR/run-candle-sliders-$tag/candle-before.png" \
    "$WORK_DIR/run-candle-sliders-$tag/candle-after.png"
  run_journey_impl best-effort "$mode" "candle-relaunch-$tag" "$CANDLE_APK" \
    "tests/journeys/com.elasticrock.candle/relaunch.auto" "$candle_prefix"

  echo "validate_realworld [$tag]: Open Calculator journeys (math, menu, About, quick keys, Settings, relaunch)"
  local calc_prefix="$WORK_DIR/prefix-calc-$tag"
  run_journey_impl strict "$mode" "calc-math-$tag" "$OPENCALC_APK" \
    "tests/journeys/com.darkempire78.opencalculator/smoke-math-about.auto" "$calc_prefix"
  run_journey_impl strict "$mode" "calc-quick-keys-$tag" "$OPENCALC_APK" \
    "tests/journeys/com.darkempire78.opencalculator/quick-keys.auto" "$calc_prefix"
  run_journey_impl strict "$mode" "calc-settings-$tag" "$OPENCALC_APK" \
    "tests/journeys/com.darkempire78.opencalculator/smoke-settings.auto" "$calc_prefix"
  run_journey_impl strict "$mode" "calc-relaunch-$tag" "$OPENCALC_APK" \
    "tests/journeys/com.darkempire78.opencalculator/relaunch-math.auto" "$calc_prefix"

  echo "validate_realworld [$tag]: Currency journey (Help -> back -> add/select BRL -> relaunch persists BRL)"
  local currency_prefix="$WORK_DIR/prefix-currency-$tag"
  run_journey_impl strict "$mode" "currency-brl-$tag" "$CURRENCY_APK" \
    "tests/journeys/org.billthefarmer.currency/help-and-brl.auto" "$currency_prefix"
  grep -q 'text="BRL" resource-id="org.billthefarmer.currency:id/name"' \
    "$WORK_DIR/run-currency-brl-$tag/currency-final.xml" \
    || fail "Currency [$tag] did not switch active base currency to BRL"
  run_journey_impl strict "$mode" "currency-relaunch-$tag" "$CURRENCY_APK" \
    "tests/journeys/org.billthefarmer.currency/relaunch-brl.auto" "$currency_prefix"
  grep -q 'text="BRL" resource-id="org.billthefarmer.currency:id/name"' \
    "$WORK_DIR/run-currency-relaunch-$tag/currency-relaunch.xml" \
    || fail "Currency [$tag] did not persist active base currency BRL across relaunch"
}

run_suite default jit
if [ "$RUN_CGDIFF" = "1" ]; then
  run_suite cgdiff cgdiff
fi

echo "validate_realworld: OK"
