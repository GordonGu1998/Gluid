#!/usr/bin/env python3
"""Run src/state.cpp on many threads under the address and thread sanitizers (macOS and Linux)."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
GLUID = HERE.parent.parent
CHECKS = {"address": "-fsanitize=address,undefined", "thread": "-fsanitize=thread"}
REPORTS = ("ERROR: AddressSanitizer", "WARNING: ThreadSanitizer", "runtime error:")
# The folders build.rs compiles CoolProp with, under vendor/
INCLUDES = [
    "boost",
    "coolprop",
    "eigen",
    "msgpack",
    "coolprop/externals/miniz-3.1.1",
    "coolprop/externals/incbin",
    "fmt",
    "json",
    "valijson",
    "if97",
    "refprop_headers",
    "coolprop/include",
    "coolprop/src",
]


def build_library(name, flags):
    """Compile CoolProp and state.cpp with a sanitizer and return the folder of the libraries."""
    target = GLUID / "target" / f"sanitize-{name}"
    env = dict(os.environ, CXXFLAGS=f"{flags} -g", CFLAGS=f"{flags} -g")
    env["CARGO_TARGET_DIR"] = str(target)
    env.pop("GLUID_CHECK_ONLY", None)
    subprocess.run(["cargo", "build", "--release", "-p", "gluid"], cwd=GLUID, env=env, check=True)
    built = target.glob("release/build/gluid-*/out/libgluid_coolprop.a")
    return max(built, key=lambda path: path.stat().st_mtime).parent


def build_program(name, flags):
    """Link the stress program against the sanitized libraries."""
    out = build_library(name, flags)
    compiler = os.environ.get("CXX") or shutil.which("clang++") or "g++"
    program = out / "direct"
    command = [compiler, "-std=c++17", "-O1", "-g", "-w", "-pthread", *flags.split()]
    command += ["-DNDEBUG", "-DEXTERNC", "-DVALIJSON_USE_EXCEPTIONS=1"]
    command += [f"-I{GLUID / 'vendor' / folder}" for folder in INCLUDES]
    command += [f"-I{out / 'generated'}", str(HERE / "direct.cpp")]
    command += [str(out / "libgluid_coolprop.a"), str(out / "libgluid_miniz.a"), "-o", str(program)]
    subprocess.run(command, check=True)
    return program


def run(program, *args):
    """Run the program and return its exit code and everything it printed."""
    result = subprocess.run([str(program), *args], capture_output=True, text=True, errors="replace")
    return result.returncode, result.stdout + result.stderr


def main():
    failed = []
    for name, flags in CHECKS.items():
        program = build_program(name, flags)
        code, output = run(program)
        found = [report for report in REPORTS if report in output]
        if code != 0 or found:
            failed.append(name)
            print(output[-4000:])
        # A silent detector proves nothing unless it reports a race made on purpose
        if name == "thread" and "WARNING: ThreadSanitizer" not in run(program, "race")[1]:
            failed.append("thread control")
        print(f"{name}: exit {code}, reports {found or 'none'}")
    if failed:
        sys.exit(f"error: failed checks: {', '.join(failed)}")


if __name__ == "__main__":
    main()
