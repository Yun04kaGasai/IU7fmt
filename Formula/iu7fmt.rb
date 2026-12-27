class Iu7fmt < Formula
  desc "C source formatter for BMSTU IU7 style rules"
  homepage "https://github.com/Yun04kaGasai/IU7fmt"
  url "https://github.com/Yun04kaGasai/IU7fmt/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "ba00373e2e27ccb0bdc80cc972c2c6ae3c80be15d6aa32b800a594dc3c922f5b"
  license "GPL-3.0-only"

  bottle do
    root_url "https://github.com/Yun04kaGasai/IU7fmt/releases/download/v0.1.0"
    sha256 cellar: :any_skip_relocation, arm64_sequoia: "72da9af52ff989179bdda1907b9c2cf98c9100788217c9216a98b02767706e92"
    sha256 cellar: :any_skip_relocation, sequoia:       "8645940159de3beb5f622fdc50cb5293bc86690e3d905929c370fbe2df4159ea"
  end

  depends_on :macos

  on_arm do
    depends_on "rust" => :build
    depends_on "llvm"
    depends_on "python"
  end

  # Intel is Homebrew Tier 3: reuse our verified native release.
  on_intel do
    resource "intel-bin" do
      url "https://github.com/Yun04kaGasai/IU7fmt/releases/download/v0.1.0/iu7fmt-0.1.0-macos-x86_64.pkg", using: :nounzip
      sha256 "b8fcf625d2f89365d7f32369a059cf45e4801b692f804fad5786872380f9df7a"
    end
  end

  def install
    if Hardware::CPU.intel?
      resource("intel-bin").stage do
        system "pkgutil", "--expand-full", Dir["*.pkg"].fetch(0), "expanded"
        bin.install Dir["expanded/**/usr/local/bin/iu7fmt"].fetch(0)
      end
    else
      system "cargo", "install", *std_cargo_args
    end
    pkgshare.install "packaging/setup-checker.py"
    doc.install "THIRD_PARTY_NOTICES.md"
  end

  def caveats
    <<~EOS
      IU7fmt requires a locally obtained original CodeChecker archive.
      On Intel, install LLVM 19+ (clang and clang-format) and Python 3 separately.
      Run:
        python3 #{opt_pkgshare}/setup-checker.py /path/to/CodeChecker-master.zip
        iu7fmt doctor
    EOS
  end

  test do
    assert_equal "iu7fmt #{version}", shell_output("#{bin}/iu7fmt --version").strip
    assert_predicate pkgshare/"setup-checker.py", :file?
    if Hardware::CPU.arm?
      assert_match "clang version", shell_output("#{Formula["llvm"].opt_bin}/clang --version")
      assert_match "clang-format version", shell_output("#{Formula["llvm"].opt_bin}/clang-format --version")
    end
  end
end
