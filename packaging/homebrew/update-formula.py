"""Pin a Homebrew formula to a released source archive; remove stale bottles."""

import hashlib
import pathlib
import re
import sys
import tarfile
import tomllib


def render(formula, archive, tag, intel_checksum):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("expected stable vX.Y.Z tag")
    with tarfile.open(archive, "r:gz") as source:
        names = [name for name in source.getnames() if re.fullmatch(r"[^/]+/Cargo.toml", name)]
        if len(names) != 1:
            raise ValueError("expected one root Cargo.toml")
        with source.extractfile(names[0]) as manifest:
            version = tomllib.loads(manifest.read().decode())["package"]["version"]
        if tag != f"v{version}":
            raise ValueError("release and Cargo.toml versions differ")
    with open(archive, "rb") as payload:
        digest = hashlib.file_digest(payload, "sha256").hexdigest()
    if not re.fullmatch(r"[0-9a-f]{64}", intel_checksum):
        raise ValueError("invalid Intel package checksum")
    contents = formula.read_text()
    contents = re.sub(r"\n  bottle do\n.*?\n  end\n", "\n", contents, flags=re.S)
    contents, urls = re.subn(r"(?m)^  url \"[^\"]+\"$", f"  url \"https://github.com/Yun04kaGasai/IU7fmt/archive/refs/tags/{tag}.tar.gz\"", contents)
    contents, hashes = re.subn(r"(?m)^  sha256 \"[0-9a-f]{64}\"$", f"  sha256 \"{digest}\"", contents)
    contents, intel_urls = re.subn(r'(?m)^      url "[^"]+", using: :nounzip$', f'      url "https://github.com/Yun04kaGasai/IU7fmt/releases/download/{tag}/iu7fmt-{version}-macos-x86_64.pkg", using: :nounzip', contents)
    contents, intel_hashes = re.subn(r'(?m)^      sha256 "[0-9a-f]{64}"$', f'      sha256 "{intel_checksum}"', contents)
    if (urls, hashes, intel_urls, intel_hashes) != (1, 1, 1, 1):
        raise ValueError("expected a single source URL and checksum")
    formula.write_text(contents)


if __name__ == "__main__":
    render(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3], sys.argv[4])
