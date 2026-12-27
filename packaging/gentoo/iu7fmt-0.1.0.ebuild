EAPI=8
CRATES="
    aho-corasick@1.1.5
    bitflags@2.13.2
    cfg-if@1.0.5
    errno@0.3.15
    fastrand@2.5.0
    getrandom@0.4.4
    libc@0.2.191
    linux-raw-sys@0.12.1
    memchr@2.8.4
    once_cell@1.21.4
    r-efi@7.2.0
    regex@1.13.2
    regex-automata@0.4.19
    regex-syntax@0.8.12
    rustix@1.1.6
    similar@2.7.0
    tempfile@3.27.0
    windows-link@0.2.1
    windows-sys@0.61.2
"
inherit cargo
DESCRIPTION="IU7 C coursework formatter and style checker"
HOMEPAGE="https://github.com/Yun04kaGasai/IU7fmt"
SRC_URI="https://github.com/Yun04kaGasai/IU7fmt/archive/refs/tags/v${PV}.tar.gz -> ${P}.tar.gz
    $(cargo_crate_uris)"
S="${WORKDIR}/IU7fmt-${PV}"
LICENSE="GPL-3 Apache-2.0 MIT BSD ISC Unicode-3.0"
SLOT="0"
KEYWORDS="~amd64 ~arm64"
RDEPEND=">=llvm-core/clang-19 dev-lang/python"
src_install() {
    cargo_src_install
    insinto /usr/share/iu7fmt
    doins packaging/setup-checker.py
    dodoc README.md README.en.md README.zh-CN.md THIRD_PARTY_NOTICES.md
}
