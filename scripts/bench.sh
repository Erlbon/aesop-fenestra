#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

WEATHER_APK="${AESOP_FENESTRA_WEATHER_APK:-$HOME/apks/app.weatheroverview_1.apk}"
OPENCALC_APK="${AESOP_FENESTRA_OPENCALC_APK:-$HOME/apks/com.darkempire78.opencalculator_53.apk}"
CANDLE_APK="${AESOP_FENESTRA_CANDLE_APK:-$HOME/apks/com.elasticrock.candle_14.apk}"
MEDTIMER_APK="${AESOP_FENESTRA_MEDTIMER_APK:-$HOME/apks/com.exner.tools.meditationtimer_11.apk}"
CURRENCY_APK="${AESOP_FENESTRA_CURRENCY_APK:-$HOME/apks/org.billthefarmer.currency_158.apk}"

BENCH_RUNS="${BENCH_RUNS:-5}"
BENCH_DEADLINE_SECONDS="${BENCH_DEADLINE_SECONDS:-120}"
BENCH_MAX_RATIO="${BENCH_MAX_RATIO:-1.25}"
BASELINE="benchmarks/baseline.json"
RESULTS="benchmarks/results.json"
SAVE_PATH=""
MODE="report"
APP_FILTER=""

usage() {
  cat >&2 <<'EOF'
usage: scripts/bench.sh [options]
  --update-baseline        run suite and overwrite benchmarks/baseline.json
  --check                  exit nonzero if wall_ms or interaction_ms regresses > BENCH_MAX_RATIO
  --compare PATH           compare results against a saved JSON snapshot
  --save PATH              also write results JSON to PATH
  --app NAME[,NAME...]     subset of apps (weather,opencalc,candle,medtimer,currency)
  --runs N                 measured launch runs per app (default: 5)
EOF
  exit 64
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --update-baseline) MODE="update"; shift ;;
    --check) MODE="check"; shift ;;
    --compare)
      [ "$#" -ge 2 ] || usage
      BASELINE="$2"
      shift 2
      ;;
    --save)
      [ "$#" -ge 2 ] || usage
      SAVE_PATH="$2"
      shift 2
      ;;
    --app)
      [ "$#" -ge 2 ] || usage
      APP_FILTER="${APP_FILTER:+${APP_FILTER},}$2"
      shift 2
      ;;
    --runs)
      [ "$#" -ge 2 ] || usage
      BENCH_RUNS="$2"
      shift 2
      ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

case "$BENCH_RUNS" in
  ''|*[!0-9]*) echo "bench: FAILED — --runs must be a positive integer" >&2; exit 64 ;;
esac
[ "$BENCH_RUNS" -gt 0 ] || { echo "bench: FAILED — --runs must be > 0" >&2; exit 64; }

ALL_APPS=(weather opencalc candle medtimer currency)
SELECTED_APPS=()
if [ -z "$APP_FILTER" ]; then
  SELECTED_APPS=("${ALL_APPS[@]}")
else
  IFS=',' read -r -a requested <<<"$APP_FILTER"
  for app in "${requested[@]}"; do
    case "$app" in
      weather|opencalc|candle|medtimer|currency) SELECTED_APPS+=("$app") ;;
      *) echo "bench: FAILED — unknown app '$app' (expected: weather,opencalc,candle,medtimer,currency)" >&2; exit 64 ;;
    esac
  done
fi

if [ "$MODE" = "update" ] && [ -n "$APP_FILTER" ]; then
  echo "bench: FAILED — --update-baseline cannot be combined with --app" >&2
  exit 64
fi

AESOP_FENESTRA_ENV_RESET=(
  -u AESOP_FENESTRA_TRACE
  -u AESOP_FENESTRA_DEX_TRACE
  -u AESOP_FENESTRA_METHOD_TRACE
  -u AESOP_FENESTRA_PREFIX
  -u AESOP_FENESTRA_HEADLESS
  -u AESOP_FENESTRA_AUTOMATION_SCRIPT
  -u AESOP_FENESTRA_AUTOMATION_LOG
  -u AESOP_FENESTRA_AUTOMATION_OPCODE_LOG
  -u AESOP_FENESTRA_AUTOMATION_USAGE_LOG
  -u AESOP_FENESTRA_AUTOMATION_RENDER_LOG
  -u AESOP_FENESTRA_AUTOMATION_METHOD_LOG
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

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/aesopfenestra-bench.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

fail() {
  echo "bench: FAILED — $1" >&2
  exit 1
}

app_apk() {
  case "$1" in
    weather) printf '%s' "$WEATHER_APK" ;;
    opencalc) printf '%s' "$OPENCALC_APK" ;;
    candle) printf '%s' "$CANDLE_APK" ;;
    medtimer) printf '%s' "$MEDTIMER_APK" ;;
    currency) printf '%s' "$CURRENCY_APK" ;;
  esac
}

app_package() {
  case "$1" in
    weather) printf '%s' "app.weatheroverview" ;;
    opencalc) printf '%s' "com.darkempire78.opencalculator" ;;
    candle) printf '%s' "com.elasticrock.candle" ;;
    medtimer) printf '%s' "com.exner.tools.meditationtimer" ;;
    currency) printf '%s' "org.billthefarmer.currency" ;;
  esac
}

app_strict_mode() {
  case "$1" in
    opencalc|currency) printf '%s' "strict" ;;
    weather|candle|medtimer) printf '%s' "best-effort" ;;
  esac
}

app_script() {
  case "$1" in
    weather)
      cat <<'EOF'
0    waitidle 8000
0    tap id action_settings
0    waittext "Measure units" 5000
0    tap 210:253
0    waittext "Fahrenheit" 4000
0    tap text "Fahrenheit"
0    waitidle 3000
EOF
      ;;
    opencalc)
      cat <<'EOF'
0    waittext "AC" 8000
100  tap text "7"
100  tap text "+"
100  tap text "8"
100  tap text "="
0    waittext "15" 3000
100  tap text "AC"
100  tap text "6"
100  tap text "×"
100  tap text "7"
100  tap text "="
0    waittext "42" 3000
0    tap id menuButton
0    waittext "Settings" 4000
0    tap text "Settings"
0    waittext "GENERAL" 5000
EOF
      ;;
    candle)
      cat <<'EOF'
0    waitidle 8000
0    tap 210:725
0    waittext "Settings" 5000
0    swipe 70:554 220:554 150 10
0    swipe 390:610 200:610 150 10
0    waitidle 3000
EOF
      ;;
    medtimer)
      cat <<'EOF'
0    waittext "Basic 1 - Arriving" 10000
0    tap 388:725
0    waittext "Create" 5000
0    tap 350:724
0    waitidle 3000
EOF
      ;;
    currency)
      cat <<'EOF'
0    waittext "EUR" 8000
0    tap id android:id/home
0    waittext "Help" 4000
0    tap text "Help"
0    waittext "Simple currency conversion." 4000
0    tap id android:id/home
0    waittext "EUR" 4000
0    tap id action_add
0    waittext "BRL" 4000
0    tap 200:242
0    waittext "Brasilian real" 4000
0    tap 200:506
0    waitidle 3000
0    assert text "BRL"
0    assert text "R$"
EOF
      ;;
  esac
}

for app in "${SELECTED_APPS[@]}"; do
  apk="$(app_apk "$app")"
  [ -f "$apk" ] || fail "benchmark APK not found for $app: $apk"
done

echo "bench: release build"
cargo build --release --offline >/dev/null 2>&1 || fail "release build failed"
BIN="target/release/aesopfenestra"

OS_NAME="$(uname -s)"

run_timed_launch() {
  local deadline="$1"
  local wall_file="$2"
  local time_log="$3"
  local stdout_log="$4"
  shift 4
  python3 - "$deadline" "$wall_file" "$time_log" "$stdout_log" "$OS_NAME" "$@" <<'PYEOF'
import os, subprocess, sys, time
deadline = int(sys.argv[1])
wall_file, time_log, stdout_log, os_name = sys.argv[2:6]
cmd = sys.argv[6:]
if os_name == "Darwin":
    wrapped = ["/usr/bin/time", "-l", *cmd]
elif os.path.exists("/usr/bin/time"):
    wrapped = ["/usr/bin/time", "-v", *cmd]
else:
    wrapped = cmd
t0 = time.perf_counter_ns()
with open(stdout_log, "wb") as out_f, open(time_log, "wb") as err_f:
    try:
        proc = subprocess.run(wrapped, stdout=out_f, stderr=err_f, timeout=deadline)
        rc = proc.returncode
    except subprocess.TimeoutExpired:
        rc = 124
elapsed_ms = round((time.perf_counter_ns() - t0) / 1_000_000.0, 2)
with open(wall_file, "w") as wf:
    wf.write(f"{elapsed_ms}\n")
sys.exit(rc)
PYEOF
}

run_scenario() {
  local name="$1"
  local apk pkg strict_mode script template_prefix
  apk="$(app_apk "$name")"
  pkg="$(app_package "$name")"
  strict_mode="$(app_strict_mode "$name")"
  script="$WORK_DIR/$name.auto"
  app_script "$name" >"$script"

  local strict_env=()
  if [ "$strict_mode" = "strict" ]; then
    strict_env+=(AESOP_FENESTRA_STRICT=1)
  else
    strict_env+=(-u AESOP_FENESTRA_STRICT)
  fi

  template_prefix="$WORK_DIR/installed-$name"
  rm -rf "$template_prefix"
  env "${AESOP_FENESTRA_ENV_RESET[@]}" \
    "${strict_env[@]}" \
    AESOP_FENESTRA_PREFIX="$template_prefix" \
    "$BIN" install "$apk" >"$WORK_DIR/$name.install.log" 2>&1 \
    || { cat "$WORK_DIR/$name.install.log" >&2; fail "$name install failed"; }

  echo "bench: $name (1 cold + $BENCH_RUNS warm-AOT runs, $strict_mode)"
  local cold_status=0
  local cold_prefix="$WORK_DIR/prefix-$name-cold"
  rm -rf "$cold_prefix"
  cp -R "$template_prefix" "$cold_prefix"

  run_timed_launch \
    "$BENCH_DEADLINE_SECONDS" \
    "$WORK_DIR/$name.cold.wall" \
    "$WORK_DIR/$name.cold.time" \
    "$WORK_DIR/$name.cold.log" \
    env "${AESOP_FENESTRA_ENV_RESET[@]}" \
    "${strict_env[@]}" \
    AESOP_FENESTRA_HEADLESS=1 \
    AESOP_FENESTRA_PREFIX="$cold_prefix" \
    AESOP_FENESTRA_AUTOMATION_SCRIPT="$script" \
    AESOP_FENESTRA_AUTOMATION_LOG="$WORK_DIR/$name.cold.csv" \
    AESOP_FENESTRA_AUTOMATION_RENDER_LOG="$WORK_DIR/$name.cold.render.csv" \
    AESOP_FENESTRA_AUTOMATION_USAGE_LOG="$WORK_DIR/$name.cold.usage.csv" \
    AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS=0 \
    "$BIN" launch "$pkg" || cold_status=$?

  if [ "$cold_status" -ne 0 ]; then
    cat "$WORK_DIR/$name.cold.log" >&2
    cat "$WORK_DIR/$name.cold.time" >&2
    rm -rf "$cold_prefix"
    fail "$name cold run exited with status $cold_status"
  fi

  if [ -d "$cold_prefix/apps/$pkg/oat" ]; then
    mkdir -p "$template_prefix/apps/$pkg/oat"
    cp "$cold_prefix/apps/$pkg/oat/"*.wart "$template_prefix/apps/$pkg/oat/" 2>/dev/null || true
  fi
  rm -rf "$cold_prefix"

  local run
  for run in $(seq 1 "$BENCH_RUNS"); do
    local status=0
    local run_prefix="$WORK_DIR/prefix-$name-$run"
    rm -rf "$run_prefix"
    cp -R "$template_prefix" "$run_prefix"

    run_timed_launch \
      "$BENCH_DEADLINE_SECONDS" \
      "$WORK_DIR/$name.$run.wall" \
      "$WORK_DIR/$name.$run.time" \
      "$WORK_DIR/$name.$run.log" \
      env "${AESOP_FENESTRA_ENV_RESET[@]}" \
      "${strict_env[@]}" \
      AESOP_FENESTRA_HEADLESS=1 \
      AESOP_FENESTRA_PREFIX="$run_prefix" \
      AESOP_FENESTRA_AUTOMATION_SCRIPT="$script" \
      AESOP_FENESTRA_AUTOMATION_LOG="$WORK_DIR/$name.$run.csv" \
      AESOP_FENESTRA_AUTOMATION_RENDER_LOG="$WORK_DIR/$name.$run.render.csv" \
      AESOP_FENESTRA_AUTOMATION_USAGE_LOG="$WORK_DIR/$name.$run.usage.csv" \
      AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS=0 \
      "$BIN" launch "$pkg" || status=$?

    rm -rf "$run_prefix"
    if [ "$status" -ne 0 ]; then
      cat "$WORK_DIR/$name.$run.log" >&2
      cat "$WORK_DIR/$name.$run.time" >&2
      fail "$name run $run exited with status $status"
    fi
  done
}

for app in "${SELECTED_APPS[@]}"; do
  run_scenario "$app"
done

SELECTED_CSV="$(IFS=','; echo "${SELECTED_APPS[*]}")"

python3 - "$WORK_DIR" "$BENCH_RUNS" "$MODE" "$BASELINE" "$RESULTS" "$SAVE_PATH" "$BENCH_MAX_RATIO" "$SELECTED_CSV" "$OS_NAME" <<'PYEOF'
import csv
import json
import math
import re
import statistics
import sys
from pathlib import Path

(
    work_dir,
    runs,
    mode,
    baseline_path,
    results_path,
    save_path,
    max_ratio,
    selected_csv,
    os_name,
) = sys.argv[1:10]
runs = int(runs)
max_ratio = float(max_ratio)
apps = [a for a in selected_csv.split(",") if a]
work = Path(work_dir)


def parse_peak_rss_mb(path: Path) -> float:
    text = path.read_text(errors="replace")
    if os_name == "Darwin":
        m = re.search(r"(\d+)\s+maximum resident set size", text)
        if m:
            return round(int(m.group(1)) / (1024.0 * 1024.0), 2)
    m = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", text)
    if m:
        return round(int(m.group(1)) / 1024.0, 2)
    return 0.0


def parse_run(app: str, tag) -> dict:
    wall_ms = float((work / f"{app}.{tag}.wall").read_text().strip())

    with open(work / f"{app}.{tag}.csv") as fh:
        rows = list(csv.DictReader(fh))
    if not rows:
        raise RuntimeError(f"empty automation log for {app} run {tag}")
    first_wait_ms = float(rows[0]["latency_ms"])
    automation_span_ms = float(rows[-1]["t_inject_ms"]) + float(rows[-1]["latency_ms"])
    launch_ms = max(0.0, wall_ms - automation_span_ms + first_wait_ms)
    interaction_ms = sum(
        float(r["latency_ms"])
        for r in rows[1:]
        if not r["action"].startswith(("waitidle", "assert", "dump", "screenshot"))
    )

    with open(work / f"{app}.{tag}.render.csv") as fh:
        render_rows = list(csv.DictReader(fh))
    surface_read_ms = sum(int(r["surface_read_us"]) for r in render_rows) / 1000.0
    surface_present_ms = sum(int(r["surface_present_us"]) for r in render_rows) / 1000.0
    draw_ms = sum(int(r["draw_us"]) for r in render_rows) / 1000.0
    frame_max_ms = max((int(r["frame_max_us"]) for r in render_rows), default=0) / 1000.0

    with open(work / f"{app}.{tag}.usage.csv") as fh:
        usage_rows = list(csv.DictReader(fh))
    cpu_user_ms = sum(int(r["user_us"]) for r in usage_rows) / 1000.0
    cpu_sys_ms = sum(int(r["system_us"]) for r in usage_rows) / 1000.0
    instructions = sum(int(r["instructions"]) for r in usage_rows)

    peak_rss_mb = parse_peak_rss_mb(work / f"{app}.{tag}.time")

    return {
        "wall_ms": round(wall_ms, 2),
        "launch_ms": round(launch_ms, 2),
        "interaction_ms": round(interaction_ms, 2),
        "surface_read_ms": round(surface_read_ms, 2),
        "surface_present_ms": round(surface_present_ms, 2),
        "draw_ms": round(draw_ms, 2),
        "frame_max_ms": round(frame_max_ms, 2),
        "cpu_user_ms": round(cpu_user_ms, 2),
        "cpu_sys_ms": round(cpu_sys_ms, 2),
        "instructions": instructions,
        "peak_rss_mb": peak_rss_mb,
    }


METRIC_ORDER = [
    ("wall_ms", "ms"),
    ("launch_ms", "ms"),
    ("interaction_ms", "ms"),
    ("surface_read_ms", "ms"),
    ("surface_present_ms", "ms"),
    ("draw_ms", "ms"),
    ("frame_max_ms", "ms"),
    ("cpu_user_ms", "ms"),
    ("cpu_sys_ms", "ms"),
    ("instructions", ""),
    ("peak_rss_mb", "MB"),
    ("cold_wall_ms", "ms"),
    ("cold_cpu_user_ms", "ms"),
    ("cold_instructions", ""),
    ("cold_frame_max_ms", "ms"),
]

COLD_METRIC_MAP = {
    "cold_wall_ms": "wall_ms",
    "cold_cpu_user_ms": "cpu_user_ms",
    "cold_instructions": "instructions",
    "cold_frame_max_ms": "frame_max_ms",
}

CHECK_METRICS = {"wall_ms", "interaction_ms"}

results = {"schema": 2, "runs": runs, "apps": {}}
for app in apps:
    cold_run = parse_run(app, "cold")
    per_run = [parse_run(app, r) for r in range(1, runs + 1)]
    app_summary = {}
    for key, _unit in METRIC_ORDER:
        if key in COLD_METRIC_MAP:
            val = cold_run[COLD_METRIC_MAP[key]]
            app_summary[key] = {"median": val, "samples": [val]}
            continue
        samples = [r[key] for r in per_run]
        med = statistics.median(samples)
        if key == "instructions":
            med = int(round(med))
        else:
            med = round(med, 2)
        app_summary[key] = {"median": med, "samples": samples}
    results["apps"][app] = app_summary

Path(results_path).parent.mkdir(parents=True, exist_ok=True)
Path(results_path).write_text(json.dumps(results, indent=2) + "\n")
if save_path:
    Path(save_path).parent.mkdir(parents=True, exist_ok=True)
    Path(save_path).write_text(json.dumps(results, indent=2) + "\n")

baseline = {}
if Path(baseline_path).exists():
    raw = json.loads(Path(baseline_path).read_text())
    if raw.get("schema") == 2:
        baseline = raw.get("apps", {})


def fmt_val(key: str, val) -> str:
    if key in ("instructions", "cold_instructions"):
        return f"{val / 1_000_000.0:>7.1f}M"
    return f"{val:>8.1f}"


def fmt_delta(cur, base) -> str:
    if not base:
        return ""
    pct = ((cur - base) / base) * 100.0
    speedup = base / cur if cur > 0 else 0.0
    sign = "+" if pct >= 0 else ""
    return f"  (base {base:>7.1f}, {sign}{pct:>5.1f}%, {speedup:.2f}x)"


print(f"\nbench: medians over {runs} warm-AOT runs + 1 cold first-launch (Skia paint ON, strictness matching validate.sh)")
regressed = []
ratios_by_metric = {k: [] for k, _ in METRIC_ORDER}

for app in apps:
    print(f"\n[{app}]")
    base_app = baseline.get(app, {})
    for key, unit in METRIC_ORDER:
        cur = results["apps"][app][key]["median"]
        base = base_app.get(key, {}).get("median")
        suffix = ""
        if base and base > 0:
            ratio = cur / base
            ratios_by_metric[key].append(ratio)
            if key in ("instructions", "cold_instructions"):
                pct = ((cur - base) / base) * 100.0
                speedup = base / cur if cur > 0 else 0.0
                sign = "+" if pct >= 0 else ""
                suffix = f"  (base {base / 1_000_000.0:>6.1f}M, {sign}{pct:>5.1f}%, {speedup:.2f}x)"
            else:
                suffix = fmt_delta(cur, base)
            if key in CHECK_METRICS and ratio > max_ratio:
                regressed.append(f"{app}.{key} ({ratio:.2f}x)")
        unit_str = f" {unit}" if unit else "  "
        print(f"  {key:18} {fmt_val(key, cur)}{unit_str}{suffix}")

if baseline:
    print("\n[geomean across matched apps]")
    for key, _unit in METRIC_ORDER:
        rs = ratios_by_metric[key]
        if not rs:
            continue
        geo = math.exp(sum(math.log(max(r, 1e-9)) for r in rs) / len(rs))
        pct = (geo - 1.0) * 100.0
        speedup = 1.0 / geo if geo > 0 else 0.0
        sign = "+" if pct >= 0 else ""
        print(f"  {key:18} {sign}{pct:>5.1f}%  ({speedup:.2f}x)")

if mode == "update":
    Path(baseline_path).write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nbench: baseline updated -> {baseline_path}")
elif regressed:
    print(f"\nbench: REGRESSED >{max_ratio:.2f}x: {', '.join(regressed)}")
    if mode == "check":
        sys.exit(1)
PYEOF
