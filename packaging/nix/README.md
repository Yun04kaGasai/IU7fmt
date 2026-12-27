# Nix

Build with `nix-build packaging/nix/default.nix` using a Nixpkgs channel that provides LLVM 19 and Rust supporting the lockfile. Install via `nix-env -f packaging/nix/default.nix -i` or callPackage from your own configuration. Run setup-checker.py using Python in a C++ development shell. Recipe is not yet validated by a live Nix build.
