# Native Linux packages

The release workflow builds static Linux ELF executables for amd64 and arm64
and packages them in each distribution's native format. No portable binary
archives are published.

| Distribution / family | Format | Install (replace the filename with your architecture's asset) |
| --- | --- | --- |
| Debian, Ubuntu and compatible derivatives | `.deb` | `sudo apt install ./iu7fmt_0.1.0-1_amd64.deb` |
| Fedora, recent RHEL-compatible distributions | `.rpm` | `sudo dnf install ./iu7fmt-0.1.0-1.x86_64.rpm` |
| openSUSE / compatible RPM distributions | `.rpm` | `sudo zypper install ./iu7fmt-0.1.0-1.x86_64.rpm` |
| Arch Linux (x86_64), compatible Arch Linux ARM (aarch64) | `.pkg.tar.zst` | `sudo pacman -U ./iu7fmt-0.1.0-1-x86_64.pkg.tar.zst` |
| Alpine Linux | `.apk` | `sudo apk add ./iu7fmt-0.1.0-r1.x86_64.apk` |

For manually downloaded Alpine packages, the package must be trusted by the
local APK keyring; unsigned local release packages require explicitly allowing
untrusted packages after inspecting the source and verifying release checksums.
Do not globally disable signature verification. Other package managers may
likewise warn about unsigned local packages.

LLVM/Clang and clang-format **19 or newer** are required. The package metadata
pulls the native tools from the distribution. On older releases that do not
provide a compatible version, install the required LLVM release from a supported
repository or update the distribution. The RPM uses file-level dependencies
so DNF and Zypper resolve the corresponding executable providers without
hard-coding distribution-specific package names.

The original reference CodeChecker source is **not redistributed**. Obtain the
archive through the university and run the installed helper as your ordinary
user (without sudo):

```bash
python3 /usr/share/iu7fmt/setup-checker.py /path/to/CodeChecker-master.zip
iu7fmt doctor
```

The Python helper and local C++ toolchain allow the reference checker to be
built per-user; no university source archive or prebuilt university binaries
are shipped with these packages.

## Build the Linux packages locally

Install nFPM v2.49.0 into a private build-tools directory. The script also
requires Python 3 and `readelf` (binutils).

```bash
GOBIN="$PWD/.build-tools" go install github.com/goreleaser/nfpm/v2/cmd/nfpm@v2.49.0
rustup target add x86_64-unknown-linux-musl
cargo build --locked --release --target x86_64-unknown-linux-musl
NFPM="$PWD/.build-tools/nfpm" packaging/linux/build.sh \
  target/x86_64-unknown-linux-musl/release/iu7fmt 0.1.0 amd64 dist
```

Use the aarch64 static target and `arm64` for ARM64 packages. The packaging
script refuses executables with a dynamic interpreter or shared-library
dependencies and verifies the ELF architecture; this keeps the Rust binary
independent of glibc and musl while still using the OS-native LLVM tools.

These are package artifacts, not hosted repositories: installation, upgrade,
and removal use the normal package manager, but automatic repository-based
updates require publishing signed package repositories separately.
