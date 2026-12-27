<p align="center">
  <img src="assets/bmstu-logo-card.png" alt="МГТУ им. Н. Э. Баумана" width="230">
  <img src="assets/it7-logo.svg" alt="ИТ7 — неофициальная адаптация" width="230">
</p>

# IU7fmt

**IU7 Formatter** — a Rust CLI for formatting C coursework according to the IU7/IT7 department code style at Bauman Moscow State Technical University.

[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/) [![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE) [![CI](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml/badge.svg)](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml)

[Русский](README.md) · **English** · [简体中文](README.zh-CN.md)

Format coursework before submission without blindly rewriting its logic. IU7fmt combines a custom clang-format profile, whitespace corrections guided by the original CodeChecker, and a source-token preservation guard.

> Independent student project; not an official university grading service.

## Quick start

```bash
iu7fmt check main.c
iu7fmt diff main.c
iu7fmt fix main.c
iu7fmt fix --backup .
iu7fmt check -I include .
iu7fmt doctor
```

`check` reports violations, `diff` previews changes, `fix` applies verified corrections, and `doctor` verifies LLVM and CodeChecker. The tool accepts C source/header files or directories; `--backup` keeps an original copy and `-I` adds include directories.

## Example

**До / Before / 格式化前**

```c
int sum(int a,int b){int result=a+b;return result;}
```

**После / After / 格式化后**

```c
int sum(int a, int b)
{
    int result = a + b;
    return result;
}
```

## Installation

Choose a native package from [Releases](https://github.com/Yun04kaGasai/IU7fmt/releases). GitHub Actions builds release packages on `vX.Y.Z` tags; manual workflow runs produce artifacts without publishing a release.

| Platform | Package |
| --- | --- |
| Debian / Ubuntu | `.deb`, x86-64 / ARM64 |
| Fedora / RHEL / openSUSE | `.rpm`, x86-64 / ARM64 |
| Arch / ARM derivatives | `.pkg.tar.zst` |
| Alpine | `.apk`, x86-64 / ARM64 |
| macOS | `.pkg`, Intel / Apple Silicon |
| Windows 10/11 | Setup.exe, x64 / ARM64 |
| Gentoo / NixOS | Source packaging recipes |

Install using apt, dnf/zypper, pacman, apk, macOS Installer or Windows Setup as appropriate. Linux packages use static musl binaries and declare native dependencies. LLVM availability depends on distro releases. These packages are currently unsigned; macOS packages are not notarized. Verify the release SHA-256 checksums before installing.

### Homebrew (macOS)

```sh
brew tap Yun04kaGasai/iu7fmt https://github.com/Yun04kaGasai/IU7fmt.git
brew install Yun04kaGasai/iu7fmt/iu7fmt
```

Update with `brew update && brew upgrade Yun04kaGasai/iu7fmt/iu7fmt`. The formula lives in this repository. On Apple Silicon, LLVM and Python are installed automatically. On Intel (Homebrew Tier 3), the verified native binary is reused; install LLVM 19+ and Python 3 separately. Set up your own CodeChecker archive separately:

```sh
python3 "$(brew --prefix iu7fmt)/share/iu7fmt/setup-checker.py" /path/to/CodeChecker-master.zip
iu7fmt doctor
```

### First run

Install LLVM/clang-format 19+ and build the original CodeChecker locally. It is not redistributed because explicit redistribution permission was not provided with the archive. Obtain the source ZIP from [the department GitLab](https://git.iu7.bmstu.ru/IU7-Projects/CodeChecker) using your own access.

On Linux:

```bash
python3 /usr/share/iu7fmt/setup-checker.py /path/to/CodeChecker-master.zip
iu7fmt doctor
```

On macOS, install LLVM (e.g. `brew install llvm`) and C++ developer tools; the helper is `/usr/local/share/iu7fmt/setup-checker.py`. On Windows, install LLVM, Python and C++ Build Tools, then invoke the helper from Developer PowerShell:

```powershell
python "$env:LOCALAPPDATA\Programs\IU7fmt\setup-checker.py" C:\path\CodeChecker-master.zip
iu7fmt doctor
```

For prebuilt CodeChecker, set `IU7_CODECHECKER_ROOT` to a root containing `CodeChecker/CodeChecker.exe`, `CodeChecker/Rules.txt` and `std_headers/`. Reference revision tested: `23aa447a55ada2cd2151d9a592522d4074738070`.

### Build from source

```bash
cargo build --locked --release
python3 packaging/setup-checker.py /path/to/CodeChecker-master.zip
cargo test --locked
```

## Validation

1. Run CodeChecker and supplemental course checks.
2. Format using the IU7 profile, refine whitespace by reference diagnostics.
3. Recheck and compare raw and preprocessed token streams. Refuse changes to macro stringification or line-number-sensitive behavior.
4. Print the diff or atomically replace the source, preserving permissions.

No identifier renaming, include reordering, type changes, or control-flow rewrites are attempted. Some issues need manual correction; the checks do not prove semantic equivalence for every possible build, and the institutional grader may differ from the supplied archived rules.

Exit status: **0** success, **1** remaining violations or proposed changes, **2** technical error or safety refusal.

## Development

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./tests/smoke.sh
cargo doc --locked --no-deps --document-private-items --open
```

Two synthetic samples went from 70 diagnostics to zero. Smoke tests check output parity, idempotence, preview isolation and macro/line guards. No institutional hidden tests are included.

## License and credits

The original project code is [GPL-3.0](LICENSE); [dependency notices](THIRD_PARTY_NOTICES.md) apply separately. Thanks to Aleksandr Ermishechkin and Ashot Avagyan, the original CodeChecker authors.

Logo sources: [МГТУ / BMSTU](https://bmstu.ru/assets/images/logo/logo.png) · [ИУ7 / IU7](https://iu7.bmstu.ru/wp-content/uploads/2021/12/iu7_logo.svg). The IT7 mark is an unofficial modification of the IU7 mark. All logos remain their respective rights holders' property; the code license does not apply to them.
