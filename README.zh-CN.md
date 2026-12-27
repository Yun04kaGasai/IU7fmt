<p align="center">
  <img src="assets/bmstu-logo-card.png" alt="МГТУ им. Н. Э. Баумана" width="230">
  <img src="assets/it7-logo.svg" alt="ИТ7 — неофициальная адаптация" width="230">
</p>

# IU7fmt

**IU7 Formatter** — 使用 Rust 编写的 C 语言代码格式化命令行工具，面向鲍曼莫斯科国立技术大学 ИУ7/ИТ7 系的课程代码规范。

[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/) [![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE) [![CI](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml/badge.svg)](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml)

[Русский](README.md) · [English](README.en.md) · **简体中文**

> 本中文 README 由人工智能辅助翻译。如有歧义，请以俄语原文为准。

在提交实验作业之前调整代码格式，而不是盲目修改程序逻辑。IU7fmt 结合定制的 clang-format 配置、原版 CodeChecker 的诊断信息以及源码词法单元校验。

> 独立学生项目，并非学校的官方评分服务。

## 快速开始

```bash
iu7fmt check main.c
iu7fmt diff main.c
iu7fmt fix main.c
iu7fmt fix --backup .
iu7fmt check -I include .
iu7fmt doctor
```

`check` 检查代码，`diff` 预览差异，`fix` 应用经过验证的修改，`doctor` 检查 LLVM 和 CodeChecker 是否可用。支持 `.c`、`.h` 文件及目录；未指定路径时使用当前目录。`--backup` 保存原文件，`-I` 指定额外头文件目录。

## 示例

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

## 安装

在 [Releases](https://github.com/Yun04kaGasai/IU7fmt/releases) 中选择适用于系统的原生软件包。GitHub Actions 在 `vX.Y.Z` 标签上生成发布包；手动运行工作流仅生成构建产物。

| 平台 | 安装包 |
| --- | --- |
| Debian / Ubuntu | `.deb`，x86-64 / ARM64 |
| Fedora / RHEL / openSUSE | `.rpm`，x86-64 / ARM64 |
| Arch Linux / ARM 衍生版 | `.pkg.tar.zst` |
| Alpine | `.apk`，x86-64 / ARM64 |
| macOS | `.pkg`，Intel / Apple Silicon |
| Windows 10/11 | Setup.exe，x64 / ARM64 |
| Gentoo / NixOS | 源码打包配方 |

使用对应的软件包管理器、macOS Installer 或 Windows 安装程序。Linux 二进制文件与 musl 静态链接，安装包声明原生依赖。LLVM 版本的可用性取决于发行版。当前安装包未签名，macOS 安装包未公证；安装前请核对 SHA-256 校验值。

### Homebrew (macOS)

```sh
brew tap Yun04kaGasai/iu7fmt https://github.com/Yun04kaGasai/IU7fmt.git
brew install Yun04kaGasai/iu7fmt/iu7fmt
```

使用 `brew update && brew upgrade Yun04kaGasai/iu7fmt/iu7fmt` 更新。配方位于本仓库。Apple Silicon 会自动安装 LLVM 和 Python。Intel (Homebrew Tier 3) 使用已经验证的原生二进制文件；请单独安装 LLVM 19+ 和 Python 3。请单独配置您自行获取的 CodeChecker 压缩包：

```sh
python3 "$(brew --prefix iu7fmt)/share/iu7fmt/setup-checker.py" /path/to/CodeChecker-master.zip
iu7fmt doctor
```

### 首次运行

需要 LLVM/clang-format 19+，以及本地构建的原版 CodeChecker。由于用户提供的归档没有明确的再分发许可，IU7fmt 不再分发该工具。请使用自己的访问权限，从[系 GitLab](https://git.iu7.bmstu.ru/IU7-Projects/CodeChecker) 获取源代码 ZIP，并安装 Python 3 和 C++ 编译器。

Linux：

```bash
python3 /usr/share/iu7fmt/setup-checker.py /path/to/CodeChecker-master.zip
iu7fmt doctor
```

macOS：安装 LLVM（例如 `brew install llvm`）及 C++ 开发工具，辅助脚本位于 `/usr/local/share/iu7fmt/setup-checker.py`。

Windows：安装 LLVM、Python 和 C++ Build Tools；在 Developer PowerShell 中执行：

```powershell
python "$env:LOCALAPPDATA\Programs\IU7fmt\setup-checker.py" C:\path\CodeChecker-master.zip
iu7fmt doctor
```

如果已有编译好的 CodeChecker，可设置环境变量 `IU7_CODECHECKER_ROOT`，其目录下应包含 `CodeChecker/CodeChecker.exe`、`CodeChecker/Rules.txt` 及 `std_headers/`。已测试的参考版本为 `23aa447a55ada2cd2151d9a592522d4074738070`。

### 从源码构建

```bash
cargo build --locked --release
python3 packaging/setup-checker.py /path/to/CodeChecker-master.zip
cargo test --locked
```

## 工作原理与限制

1. 使用原版 CodeChecker 和补充课程检查检测风格问题。
2. 按 IU7 格式配置进行格式化，再根据诊断信息修正空白字符。
3. 再次检查，并比较原始及预处理后的词法单元；若宏字符串化或 `__LINE__` 的结果发生变化，拒绝写入。
4. 输出差异，或原子地替换源码文件并保留权限。

不会自动重命名标识符、调整 include 顺序、改变变量类型或重写程序逻辑。某些问题需要手动修正；保护措施并不能证明所有构建配置下的语义等价。学校最新的自动检查规则可能与归档版本不同。

退出码：**0** 检查成功；**1** 有剩余问题或存在建议修改；**2** 技术错误或安全检查拒绝修改。

## 开发

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./tests/smoke.sh
cargo doc --locked --no-deps --document-private-items --open
```

在两个合成测试示例中，格式问题从 70 个减少至 0 个。集成测试检查程序输出一致性、幂等性、只读预览及宏保护。本项目不包含学校隐藏评测用例。

## 许可证与致谢

项目代码采用 [GPL-3.0](LICENSE)，第三方依赖的[许可证声明](THIRD_PARTY_NOTICES.md)另行适用。感谢原版 CodeChecker 作者 Aleksandr Ermishechkin 与 Ashot Avagyan。

标识来源：[МГТУ / BMSTU](https://bmstu.ru/assets/images/logo/logo.png) · [ИУ7 / IU7](https://iu7.bmstu.ru/wp-content/uploads/2021/12/iu7_logo.svg)。ИТ7 标识是 ИУ7 原标识的非官方改版；标识权利归各自权利人所有，不适用项目代码许可证。
