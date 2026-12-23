#!/usr/bin/env python3
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import quote


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Capture reproducible headless PNG screenshots from an APK using aesopfenestra."
    )
    parser.add_argument("apk", help="Path to the .apk file to launch")
    parser.add_argument(
        "--out-dir",
        required=True,
        help="Directory where captured PNG screenshots will be written",
    )
    parser.add_argument(
        "--script",
        help="Automation script (.auto) containing relative `screenshot <name>.png` steps",
    )
    parser.add_argument(
        "--name",
        default="01-launch.png",
        help="Output filename when --script is not provided (default: 01-launch.png)",
    )
    parser.add_argument(
        "--delay-ms",
        type=int,
        default=2500,
        help="Delay before single launch screenshot when --script is omitted (default: 2500)",
    )
    parser.add_argument(
        "--timeout-ms",
        type=int,
        default=15000,
        help="AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS timeout in milliseconds (default: 15000)",
    )
    parser.add_argument(
        "--bin",
        help="Path to aesopfenestra binary (defaults to <repo>/target/release/aesopfenestra)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Run with AESOP_FENESTRA_STRICT=1",
    )
    parser.add_argument(
        "--r2-bucket",
        help="Optional Cloudflare R2 bucket name to upload captured PNGs via `npx wrangler`",
    )
    parser.add_argument(
        "--r2-prefix",
        help="Key prefix inside the R2 bucket (e.g. screenshots/1783999001)",
    )
    parser.add_argument(
        "--public-base",
        default="https://winedroid-images.soham.sh",
        help="Public URL base used to print uploaded screenshot URLs",
    )
    return parser.parse_args()


def ensure_binary(repo_root: Path, explicit: str | None) -> Path:
    binary = Path(explicit).resolve() if explicit else repo_root / "target" / "release" / "aesopfenestra"
    if binary.is_file():
        return binary
    print(f"Building release binary at {binary}...", file=sys.stderr)
    subprocess.run(
        ["cargo", "build", "--release", "--offline"],
        cwd=repo_root,
        check=True,
    )
    if not binary.is_file():
        raise SystemExit(f"aesopfenestra binary not found after build: {binary}")
    return binary


def upload_to_r2(pngs: list[Path], bucket: str, prefix: str, public_base: str) -> None:
    clean_prefix = prefix.strip("/")
    base = public_base.rstrip("/")
    uploaded_urls: list[str] = []
    for png in pngs:
        key = f"{clean_prefix}/{png.name}" if clean_prefix else png.name
        print(f"Uploading {png.name} -> r2://{bucket}/{key} ...", file=sys.stderr)
        subprocess.run(
            [
                "npx",
                "wrangler",
                "r2",
                "object",
                "put",
                f"{bucket}/{key}",
                "--file",
                str(png),
                "--content-type",
                "image/png",
                "--remote",
            ],
            check=True,
        )
        encoded_key = "/".join(quote(part) for part in key.split("/"))
        uploaded_urls.append(f"{base}/{encoded_key}")
    print("\nUploaded screenshot URLs:")
    for url in uploaded_urls:
        print(f"  {url}")


def main() -> int:
    args = parse_args()
    repo_root = Path(__file__).resolve().parent.parent
    apk_path = Path(args.apk).resolve()
    if not apk_path.is_file():
        print(f"error: APK not found: {apk_path}", file=sys.stderr)
        return 1
    if args.r2_bucket and not args.r2_prefix:
        print("error: --r2-prefix is required when --r2-bucket is set", file=sys.stderr)
        return 1

    out_dir = Path(args.out_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    binary = ensure_binary(repo_root, args.bin)

    prefix_dir = Path(tempfile.mkdtemp(prefix="aesopfenestra-shots-"))
    generated_script: Path | None = None
    try:
        if args.script:
            script_path = Path(args.script).resolve()
            if not script_path.is_file():
                print(f"error: automation script not found: {script_path}", file=sys.stderr)
                return 1
        else:
            generated_script = prefix_dir / "capture.auto"
            generated_script.write_text(f"{args.delay_ms} screenshot {args.name}\n")
            script_path = generated_script

        before = {p.name for p in out_dir.glob("*.png")}
        env = os.environ.copy()
        env["AESOP_FENESTRA_PREFIX"] = str(prefix_dir / "prefix")
        env["AESOP_FENESTRA_HEADLESS"] = "1"
        env["AESOP_FENESTRA_AUDIO_BACKEND"] = "null"
        env["AESOP_FENESTRA_AUTOMATION_SCRIPT"] = str(script_path)
        env["AESOP_FENESTRA_WINDOW_AUTOCLOSE_MS"] = str(args.timeout_ms)
        if args.strict:
            env["AESOP_FENESTRA_STRICT"] = "1"
        else:
            env.pop("AESOP_FENESTRA_STRICT", None)

        proc = subprocess.run(
            [str(binary), str(apk_path)],
            cwd=out_dir,
            env=env,
            capture_output=True,
            text=True,
        )
        if proc.returncode != 0:
            sys.stderr.write(proc.stdout)
            sys.stderr.write(proc.stderr)
            print(f"error: aesopfenestra exited with status {proc.returncode}", file=sys.stderr)
            return proc.returncode

        captured = sorted(
            [p for p in out_dir.glob("*.png") if p.name not in before or not args.script],
            key=lambda p: p.name,
        )
        if not captured:
            captured = sorted(out_dir.glob("*.png"), key=lambda p: p.name)
        if not captured:
            print("error: no PNG screenshots were produced", file=sys.stderr)
            return 1

        print(f"Captured {len(captured)} screenshot(s) in {out_dir}:")
        for png in captured:
            print(f"  {png}")

        if args.r2_bucket:
            upload_to_r2(captured, args.r2_bucket, args.r2_prefix, args.public_base)
        return 0
    finally:
        shutil.rmtree(prefix_dir, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
