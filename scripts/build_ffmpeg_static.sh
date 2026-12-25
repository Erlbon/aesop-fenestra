#!/usr/bin/env bash
set -euo pipefail

FFMPEG_VERSION="7.1.1"
FFMPEG_SHA256="733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1"
FFMPEG_URL="https://ffmpeg.org/releases/ffmpeg-${FFMPEG_VERSION}.tar.xz"

FFMPEG_FLAGS=(
    --disable-everything
    --disable-programs
    --disable-doc
    --disable-network
    --disable-autodetect
    --disable-avdevice
    --disable-avfilter
    --disable-swscale
    --disable-postproc
    --disable-debug
    --disable-stripping
    --enable-static
    --disable-shared
    --enable-pic
    --enable-avcodec
    --enable-avformat
    --enable-avutil
    --enable-swresample
    --enable-encoder=aac
    --enable-decoder=aac,mp3,vorbis,opus,flac,pcm_s16le,pcm_f32le
    --enable-muxer=mp4,ipod,wav
    --enable-demuxer=mov,mp3,ogg,wav,flac,matroska
    --enable-protocol=file
)
VARIANT=""
if [[ "${1:-}" == "--video" ]]; then
    shift
    VARIANT="video-"
    FFMPEG_FLAGS+=(--enable-decoder=h264,hevc)
fi

detect_target_triple() {
    if [[ -n "${AESOP_FENESTRA_FFMPEG_TARGET:-}" ]]; then
        printf '%s\n' "${AESOP_FENESTRA_FFMPEG_TARGET}"
        return
    fi
    detect_host_triple
}

detect_host_triple() {
    if command -v rustc >/dev/null 2>&1; then
        rustc -vV | awk '/^host: / { print $2 }'
        return
    fi
    local os arch
    os="$(uname -s)"
    arch="$(uname -m)"
    case "${os}:${arch}" in
        Darwin:arm64) printf 'aarch64-apple-darwin\n' ;;
        Darwin:x86_64) printf 'x86_64-apple-darwin\n' ;;
        Linux:x86_64) printf 'x86_64-unknown-linux-gnu\n' ;;
        Linux:aarch64) printf 'aarch64-unknown-linux-gnu\n' ;;
        *) printf '%s-%s\n' "${arch}" "${os}" ;;
    esac
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{ print $1 }'
    else
        shasum -a 256 "$1" | awk '{ print $1 }'
    fi
}

sha256_string() {
    if command -v sha256sum >/dev/null 2>&1; then
        printf '%s' "$1" | sha256sum | awk '{ print $1 }'
    else
        printf '%s' "$1" | shasum -a 256 | awk '{ print $1 }'
    fi
}

cpu_jobs() {
    if command -v sysctl >/dev/null 2>&1 && sysctl -n hw.ncpu >/dev/null 2>&1; then
        sysctl -n hw.ncpu
    elif command -v nproc >/dev/null 2>&1; then
        nproc
    else
        printf '4\n'
    fi
}

TARGET_TRIPLE="$(detect_target_triple)"
if [[ -n "${VARIANT}" && "${TARGET_TRIPLE}" == *-windows-* ]]; then
    FFMPEG_FLAGS+=(--enable-d3d11va --enable-hwaccel=h264_d3d11va,h264_d3d11va2,hevc_d3d11va,hevc_d3d11va2)
fi
FLAGS_CANONICAL="$(printf '%s\n' "${FFMPEG_FLAGS[@]}")"
FLAGS_HASH="$(sha256_string "${FFMPEG_VERSION}:${TARGET_TRIPLE}:trimfile:${FLAGS_CANONICAL}" | cut -c1-12)"

is_msvc_target() {
    [[ "${TARGET_TRIPLE}" == *-windows-msvc ]]
}

host_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s\n' "$1"
    fi
}

default_cache_root() {
    if is_msvc_target; then
        printf '%s/.cache/aesopfenestra-ffmpeg\n' "$(cygpath -u "${USERPROFILE}")"
    else
        printf '%s/.cache/aesopfenestra-ffmpeg\n' "${HOME}"
    fi
}

CACHE_ROOT="${AESOP_FENESTRA_FFMPEG_CACHE_DIR:-$(default_cache_root)}"
TARBALL_DIR="${CACHE_ROOT}/tarballs"
TARBALL_PATH="${TARBALL_DIR}/ffmpeg-${FFMPEG_VERSION}.tar.xz"
PREFIX_DIR="${CACHE_ROOT}/ffmpeg-${FFMPEG_VERSION}-${VARIANT}${TARGET_TRIPLE}-${FLAGS_HASH}"
POINTER_FILE="${CACHE_ROOT}/current-${VARIANT}${TARGET_TRIPLE}"

if [[ "${1:-}" == "--print-prefix" ]]; then
    host_path "${PREFIX_DIR}"
    exit 0
fi

is_prefix_complete() {
    local dir="$1"
    [[ -f "${dir}/include/libavcodec/avcodec.h" ]] &&
        [[ -f "${dir}/include/libavformat/avformat.h" ]] &&
        [[ -f "${dir}/include/libswresample/swresample.h" ]] &&
        [[ -f "${dir}/include/libavutil/avutil.h" ]] &&
        [[ -f "${dir}/lib/libavcodec.a" ]] &&
        [[ -f "${dir}/lib/libavformat.a" ]] &&
        [[ -f "${dir}/lib/libswresample.a" ]] &&
        [[ -f "${dir}/lib/libavutil.a" ]]
}

mkdir -p "${CACHE_ROOT}" "${TARBALL_DIR}"

if is_prefix_complete "${PREFIX_DIR}"; then
    host_path "${PREFIX_DIR}" > "${POINTER_FILE}"
    echo "aesopfenestra-ffmpeg: cached static prefix ready at ${PREFIX_DIR}"
    exit 0
fi

if [[ ! -f "${TARBALL_PATH}" ]]; then
    echo "aesopfenestra-ffmpeg: downloading ${FFMPEG_URL}"
    TMP_TARBALL="${TARBALL_PATH}.part.$$"
    trap 'rm -f "${TMP_TARBALL}"' EXIT
    curl -fL "${FFMPEG_URL}" -o "${TMP_TARBALL}"
    mv "${TMP_TARBALL}" "${TARBALL_PATH}"
    trap - EXIT
fi

ACTUAL_SHA256="$(sha256_file "${TARBALL_PATH}")"
if [[ "${ACTUAL_SHA256}" != "${FFMPEG_SHA256}" ]]; then
    echo "aesopfenestra-ffmpeg: SHA-256 mismatch for ${TARBALL_PATH}" >&2
    echo "  expected: ${FFMPEG_SHA256}" >&2
    echo "  actual:   ${ACTUAL_SHA256}" >&2
    exit 1
fi

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/aesopfenestra-ffmpeg-build.XXXXXX")"
STAGE_DIR="${PREFIX_DIR}.stage.$$"
cleanup() {
    rm -rf "${WORK_DIR}" "${STAGE_DIR}"
}
trap cleanup EXIT

echo "aesopfenestra-ffmpeg: extracting ffmpeg-${FFMPEG_VERSION} for ${TARGET_TRIPLE}"
tar -xf "${TARBALL_PATH}" -C "${WORK_DIR}"
SRC_DIR="${WORK_DIR}/ffmpeg-${FFMPEG_VERSION}"

EXTRA_CONFIGURE_FLAGS=()
case "${TARGET_TRIPLE}" in
    x86_64-*)
        if ! command -v nasm >/dev/null 2>&1 && ! command -v yasm >/dev/null 2>&1; then
            EXTRA_CONFIGURE_FLAGS+=(--disable-x86asm)
        fi
        ;;
esac

if [[ "${TARGET_TRIPLE}" != "$(detect_host_triple)" ]]; then
    echo "aesopfenestra-ffmpeg: cross-compiling for ${TARGET_TRIPLE} on $(detect_host_triple) is not configured" >&2
    exit 1
fi

if [[ "$(uname -s)" == "Darwin" ]]; then
    EXTRA_CONFIGURE_FLAGS+=(--cc=clang)
fi

if is_msvc_target; then
    if ! command -v cl >/dev/null 2>&1; then
        echo "aesopfenestra-ffmpeg: cl.exe not on PATH; run scripts/build_ffmpeg_static.ps1 or load vcvars64 first" >&2
        exit 1
    fi
    EXTRA_CONFIGURE_FLAGS+=(--toolchain=msvc)
    export MSYS2_ENV_CONV_EXCL=CL
    export CL="-d1trimfile:$(cygpath -w "${SRC_DIR}")\\"
fi

mkdir -p "${STAGE_DIR}"
(
    cd "${SRC_DIR}"
    ./configure \
        --prefix="${STAGE_DIR}" \
        "${FFMPEG_FLAGS[@]}" \
        "${EXTRA_CONFIGURE_FLAGS[@]}"
    make -j"$(cpu_jobs)"
    make install
)

if ! is_prefix_complete "${STAGE_DIR}"; then
    echo "aesopfenestra-ffmpeg: build finished without required static archives" >&2
    exit 1
fi

rm -rf "${PREFIX_DIR}"
mv "${STAGE_DIR}" "${PREFIX_DIR}"
host_path "${PREFIX_DIR}" > "${POINTER_FILE}"
echo "aesopfenestra-ffmpeg: installed static FFmpeg ${FFMPEG_VERSION} to ${PREFIX_DIR}"
ls -lh "${PREFIX_DIR}/lib"/lib*.a
