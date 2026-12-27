#!/usr/bin/env python3
"""Build a user-provided original CodeChecker ZIP for IU7fmt, on the host OS."""
import argparse
import os
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile

FILES = ("Lex.cpp", "CodeChecker.cpp", "Syntax.cpp", "Preprocessor.cpp", "Rules.cpp")
REQUIRED = ("CodeChecker/CodeChecker.exe", "CodeChecker/Rules.txt", "std_headers")


def user_root():
    if os.name == "nt":
        return Path(os.environ["LOCALAPPDATA"]) / "IU7fmt" / "codechecker"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "IU7fmt" / "codechecker"
    return Path(os.environ.get("XDG_DATA_HOME", str(Path.home() / ".local/share"))) / "iu7fmt" / "codechecker"


def extract_reference(archive, dest):
    """Extract only the relevant directories; reject traversal, links, huge entries."""
    total = 0
    with zipfile.ZipFile(archive) as source:
        for entry in source.infolist():
            name = PurePosixPath(entry.filename)
            if name.is_absolute() or ".." in name.parts or "\\" in entry.filename:
                raise ValueError(f"unsafe archive member: {entry.filename}")
            if len(name.parts) < 3 or name.parts[1] not in ("CodeChecker", "std_headers"):
                continue
            if entry.is_dir():
                continue
            if stat.S_ISLNK(entry.external_attr >> 16):
                raise ValueError(f"symbolic link in archive: {entry.filename}")
            total += entry.file_size
            if total > 64 * 1024 * 1024:
                raise ValueError("reference ZIP exceeds 64 MiB uncompressed")
            rel = Path(*name.parts[1:])
            if not all(":" not in part for part in rel.parts):
                raise ValueError("invalid archive path")
            target = dest / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            with source.open(entry) as inp, target.open("xb") as out:
                shutil.copyfileobj(inp, out)
    for name in (*FILES, "Rules.txt"):
        if not (dest / "CodeChecker" / name).is_file():
            raise ValueError(f"missing CodeChecker/{name} in the original ZIP")
    if not (dest / "std_headers").is_dir():
        raise ValueError("missing std_headers in the original ZIP")


def build(dest, compiler):
    """Build the original, unmodified implementation with a host C++ compiler."""
    here = dest / "CodeChecker"
    cc = compiler or os.environ.get("CXX")
    if not cc:
        candidates = ("cl", "g++", "clang++", "c++") if os.name == "nt" else ("c++", "g++", "clang++")
        cc = next((p for n in candidates if (p := shutil.which(n))), None)
    if not cc:
        raise RuntimeError("C++ compiler not found; install one or use Developer PowerShell on Windows")
    executable = here / "CodeChecker.exe"
    if Path(cc).stem.lower() == "cl":
        command = [cc, "/nologo", "/EHsc", "/std:c++14", "/O2", "/Fe:CodeChecker.exe", *FILES]
    else:
        command = [cc, "-std=c++11", "-O2", "-o", "CodeChecker.exe", *FILES]
    subprocess.run(command, cwd=here, check=True, timeout=300)
    # Test the resulting executable rather than trusting its filename.
    subprocess.run([str(executable.resolve()), "--version"], cwd=here, check=True, timeout=10)
    for obj in list(here.glob("*.obj")) + list(here.glob("*.o")):
        obj.unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="original CodeChecker-master.zip obtained by the user")
    parser.add_argument("--dest", type=Path, default=user_root(), help="local reference checker root")
    parser.add_argument("--cxx", help="explicit C++ compiler executable")
    args = parser.parse_args()
    dest = args.dest.expanduser().absolute()
    if dest.exists():
        if all((dest / p).exists() for p in REQUIRED):
            print(f"CodeChecker already installed: {dest}")
            return
        raise RuntimeError(f"destination exists but is incomplete: {dest}; choose another --dest")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="iu7fmt-codechecker-", dir=dest.parent) as temp:
        staging = Path(temp) / "reference"
        staging.mkdir()
        extract_reference(args.archive, staging)
        build(staging, args.cxx)
        if dest.exists():
            raise RuntimeError(f"destination appeared during setup: {dest}")
        staging.rename(dest)
    print(f"Installed local CodeChecker: {dest}")
    print("Run: iu7fmt doctor")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, zipfile.BadZipFile) as exc:
        print(f"setup-checker: {exc}", file=sys.stderr)
        sys.exit(2)
