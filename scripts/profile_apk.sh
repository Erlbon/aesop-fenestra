#!/usr/bin/env sh
set -eu

apk_path="${1:-${AESOP_FENESTRA_BENCHMARK_APK:-}}"
if [ -z "$apk_path" ]; then
  echo "usage: scripts/profile_apk.sh /path/to/app.apk" >&2
  echo "or set AESOP_FENESTRA_BENCHMARK_APK=/path/to/app.apk" >&2
  exit 64
fi

AESOP_FENESTRA_TRACE="${AESOP_FENESTRA_TRACE:-perf,runtime,launch,inspect,install,ui,render}" \
  cargo run -- "$apk_path"
