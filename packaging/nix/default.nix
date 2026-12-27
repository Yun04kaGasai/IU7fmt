{ pkgs ? import <nixpkgs> {} }:
let
  llvm = pkgs.llvmPackages_19;
in pkgs.rustPlatform.buildRustPackage {
  pname = "iu7fmt";
  version = "0.1.0";
  src = pkgs.lib.cleanSourceWith {
    src = ../..;
    filter = path: type: !(builtins.elem (baseNameOf path) [ "target" "vendor" "dist" ".git" ]);
  };
  cargoLock.lockFile = ../../Cargo.lock;
  nativeBuildInputs = [ pkgs.makeWrapper ];
  postInstall = ''
    install -Dm755 packaging/setup-checker.py "$out/share/iu7fmt/setup-checker.py"
    install -Dm644 README.md "$out/share/doc/iu7fmt/README.md"
    install -Dm644 THIRD_PARTY_NOTICES.md "$out/share/doc/iu7fmt/THIRD_PARTY_NOTICES.md"
    wrapProgram "$out/bin/iu7fmt" --prefix PATH : ${pkgs.lib.makeBinPath [ llvm.clang llvm.clang-tools ]}
  '';
  meta = {
    description = "IU7 C coursework formatter and style checker";
    homepage = "https://github.com/Yun04kaGasai/IU7fmt";
    license = pkgs.lib.licenses.gpl3Only;
    platforms = pkgs.lib.platforms.linux ++ pkgs.lib.platforms.darwin;
    mainProgram = "iu7fmt";
  };
}
