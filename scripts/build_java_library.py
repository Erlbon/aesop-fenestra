#!/usr/bin/env python3
"""Build java-library/classes.dex from java-library/src.

Usage: python scripts/build_java_library.py <javac or javac.exe> <r8.jar>

javac (JDK 17) compiles the source files of the classes in java-library/classes.txt
against java.base patched with java-library/src. D8 turns the classes named in java-library/classes.txt into one
DEX file; all other compiled classes are only its classpath. Run it with the same
tools as java-library/README.md names and the result is byte for byte the
committed java-library/classes.dex.
"""
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

LIBRARY = Path(__file__).resolve().parent.parent / "java-library"
MIN_API = "26"


def run(command, what):
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"{what} failed with exit code {result.returncode}\n{result.stdout}{result.stderr}")


def listed_classes():
    return [line.strip() for line in (LIBRARY / "classes.txt").read_text(encoding="utf-8").splitlines() if line.strip()]


def compile_sources(javac, work):
    src = LIBRARY / "src"
    # javac reads the rest of src only when these files need it; handing it all of src would compile files that do not build as plain Java 17.
    named = {src / (name.split("$")[0] + ".java") for name in listed_classes()}
    files = sorted(path.as_posix() for path in named if path.exists())
    arguments = work / "javac-files.txt"
    arguments.write_text("\n".join(f'"{name}"' for name in files) + "\n", encoding="utf-8")
    classes = work / "classes"
    classes.mkdir()
    run(
        [
            javac, "-encoding", "UTF-8", "-proc:none", "-nowarn", "-Xlint:none",
            "-g:source,lines", "-source", "17", "-target", "17",
            "--limit-modules", "java.base", "--patch-module", f"java.base={src.as_posix()}",
            "-implicit:class", "-d", str(classes), f"@{arguments}",
        ],
        "javac",
    )
    return classes, len(files)


def write_jars(classes, work):
    wanted = listed_classes()
    program, classpath = work / "program.jar", work / "classpath.jar"
    with zipfile.ZipFile(program, "w") as jar:
        for name in sorted(wanted):
            jar.write(classes / f"{name}.class", f"{name}.class")
    with zipfile.ZipFile(classpath, "w") as jar:
        for folder, _, names in os.walk(classes):
            for name in sorted(names):
                path = Path(folder) / name
                jar.write(path, path.relative_to(classes).as_posix())
    return program, classpath, len(wanted)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    javac, r8 = sys.argv[1], sys.argv[2]
    found = shutil.which(javac)
    if found is None:
        sys.exit(f"{javac} not found")
    java = Path(found).resolve().with_name("java.exe" if os.name == "nt" else "java")
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        classes, source_count = compile_sources(found, work)
        program, classpath, wanted = write_jars(classes, work)
        output = work / "dex"
        output.mkdir()
        run(
            [
                str(java), "-Xmx1g", "-XX:+UseSerialGC", "-cp", r8, "com.android.tools.r8.D8",
                "--release", "--thread-count", "4", "--min-api", MIN_API, "--android-platform-build",
                "--classpath", str(classpath), "--output", str(output), str(program),
            ],
            "D8",
        )
        built, target = output / "classes.dex", LIBRARY / "classes.dex"
        if not target.exists() or built.read_bytes() != target.read_bytes():
            shutil.copyfile(built, target)
    print(f"compiled {source_count} source files, put {wanted} classes into {LIBRARY / 'classes.dex'}")


if __name__ == "__main__":
    main()
