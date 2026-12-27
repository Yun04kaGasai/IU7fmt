class Iu7fmt < Formula
  desc "C source formatter for BMSTU IU7 style rules"
  homepage "https://github.com/Yun04kaGasai/IU7fmt"
  url "https://github.com/Yun04kaGasai/IU7fmt/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "ba00373e2e27ccb0bdc80cc972c2c6ae3c80be15d6aa32b800a594dc3c922f5b"
  license "GPL-3.0-only"

  depends_on "rust" => :build
  depends_on "llvm"
  depends_on "python"

  def install
    system "cargo", "install", *std_cargo_args
    pkgshare.install "packaging/setup-checker.py"
    doc.install "THIRD_PARTY_NOTICES.md"
  end

  def caveats
    <<~EOS
      IU7fmt requires a locally obtained original CodeChecker archive.
      Run:
        python3 #{opt_pkgshare}/setup-checker.py /path/to/CodeChecker-master.zip
        iu7fmt doctor
    EOS
  end

  test do
    assert_equal "iu7fmt #{version}", shell_output("#{bin}/iu7fmt --version").strip
    assert_predicate pkgshare/"setup-checker.py", :file?
    assert_match "clang version", shell_output("#{Formula["llvm"].opt_bin}/clang --version")
    assert_match "clang-format version", shell_output("#{Formula["llvm"].opt_bin}/clang-format --version")
  end
end
