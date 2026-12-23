#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT_DIR="$(pwd)"
TEST_APPS_DIR="$ROOT_DIR/test-apps"
OUT_DIR="$TEST_APPS_DIR/apks"
GRADLE_VERSION="9.4.1"
KEYSTORE_DIR="$TEST_APPS_DIR/.keystore"
KEYSTORE_PATH="$KEYSTORE_DIR/test-release.jks"
KEYSTORE_PASS="aesopfenestra"
KEY_ALIAS="aesopfenestra-test"

if [ -z "${ANDROID_HOME:-}" ]; then
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then
    export ANDROID_HOME="$ANDROID_SDK_ROOT"
  elif [ -d "$HOME/Library/Android/sdk" ]; then
    export ANDROID_HOME="$HOME/Library/Android/sdk"
  elif [ -d "$HOME/Android/Sdk" ]; then
    export ANDROID_HOME="$HOME/Android/Sdk"
  else
    echo "build_test_apps: ANDROID_HOME is not set and no Android SDK was found" >&2
    exit 1
  fi
fi

if [ -z "${JAVA_HOME:-}" ]; then
  if [ -d "/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home" ]; then
    export JAVA_HOME="/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home"
  elif [ -d "/opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home" ]; then
    export JAVA_HOME="/opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home"
  fi
fi

resolve_gradle() {
  if [ -n "${GRADLE_BIN:-}" ] && [ -x "$GRADLE_BIN" ]; then
    printf '%s' "$GRADLE_BIN"
    return 0
  fi

  local cached_wrapper
  cached_wrapper="$(find "$HOME/.gradle/wrapper/dists/gradle-${GRADLE_VERSION}-bin" -maxdepth 4 -path "*/gradle-${GRADLE_VERSION}/bin/gradle" 2>/dev/null | head -n 1 || true)"
  if [ -n "$cached_wrapper" ] && [ -x "$cached_wrapper" ]; then
    printf '%s' "$cached_wrapper"
    return 0
  fi

  local local_dist="$TEST_APPS_DIR/.gradle-dist/gradle-${GRADLE_VERSION}/bin/gradle"
  if [ -x "$local_dist" ]; then
    printf '%s' "$local_dist"
    return 0
  fi

  if command -v gradle >/dev/null 2>&1; then
    printf '%s' "$(command -v gradle)"
    return 0
  fi

  mkdir -p "$TEST_APPS_DIR/.gradle-dist"
  local zip_path="$TEST_APPS_DIR/.gradle-dist/gradle-${GRADLE_VERSION}-bin.zip"
  echo "build_test_apps: downloading Gradle ${GRADLE_VERSION}..." >&2
  curl -fL "https://services.gradle.org/distributions/gradle-${GRADLE_VERSION}-bin.zip" -o "$zip_path"
  unzip -q -o "$zip_path" -d "$TEST_APPS_DIR/.gradle-dist"
  rm -f "$zip_path"
  printf '%s' "$local_dist"
}

GRADLE_EXEC="$(resolve_gradle)"

KEYTOOL_BIN="keytool"
if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/keytool" ]; then
  KEYTOOL_BIN="$JAVA_HOME/bin/keytool"
fi

if [ ! -f "$KEYSTORE_PATH" ]; then
  mkdir -p "$KEYSTORE_DIR"
  "$KEYTOOL_BIN" -genkeypair -v \
    -keystore "$KEYSTORE_PATH" \
    -storepass "$KEYSTORE_PASS" \
    -keypass "$KEYSTORE_PASS" \
    -alias "$KEY_ALIAS" \
    -keyalg RSA \
    -keysize 2048 \
    -validity 10000 \
    -dname "CN=Winedroid Test, OU=QA, O=Winedroid, L=Local, S=Local, C=US" >/dev/null 2>&1
fi

ALL_APPS=(xml-kitchensink compose-kitchensink canvas-arcade gles2-quad gles1-cube)
APPS=()
if [ "$#" -eq 0 ]; then
  APPS=("${ALL_APPS[@]}")
else
  for app in "$@"; do
    case "$app" in
      xml-kitchensink|compose-kitchensink|canvas-arcade|gles2-quad|gles1-cube) APPS+=("$app") ;;
      *)
        echo "build_test_apps: unknown app '$app' (expected: xml-kitchensink, compose-kitchensink, canvas-arcade, gles2-quad, gles1-cube)" >&2
        exit 64
        ;;
    esac
  done
fi

TASKS=()
for app in "${APPS[@]}"; do
  TASKS+=(":${app}:assembleRelease")
done

"$GRADLE_EXEC" -p "$TEST_APPS_DIR" \
  "-Pwinedroid.storeFile=$KEYSTORE_PATH" \
  "-Pwinedroid.storePassword=$KEYSTORE_PASS" \
  "-Pwinedroid.keyAlias=$KEY_ALIAS" \
  "-Pwinedroid.keyPassword=$KEYSTORE_PASS" \
  "${TASKS[@]}"

mkdir -p "$OUT_DIR"
for app in "${APPS[@]}"; do
  src_apk="$TEST_APPS_DIR/$app/build/outputs/apk/release/${app}-release.apk"
  if [ ! -f "$src_apk" ]; then
    echo "build_test_apps: expected APK not found: $src_apk" >&2
    exit 1
  fi
  dst_apk="$OUT_DIR/${app}-release.apk"
  mv -f "$src_apk" "$dst_apk"
  size_kb="$(du -k "$dst_apk" | awk '{print $1}')"
  echo "build_test_apps: built $dst_apk (${size_kb} KB)"
done
