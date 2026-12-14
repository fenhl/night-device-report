{
    inputs = {
        flake.url = "github:fenhl/flake";
        rust-overlay = {
            url = "github:oxalica/rust-overlay";
            inputs.nixpkgs.follows = "flake/nixpkgs";
        };
    };
    outputs = attrs: attrs.flake.lib {
        overlays = [
            attrs.rust-overlay.overlays.default
        ];
        devShells.pre-commit = { pkgs, ... }: {
            packages = with pkgs; [
                rust-bin.nightly.latest.default # nightly cargo, required to run the pre-commit script
            ];
        };
        packages.default = { pkgs, ... }: let
            manifest = (pkgs.lib.importTOML ./Cargo.toml).package;
        in pkgs.rustPlatform.buildRustPackage {
            inherit (manifest) version;
            pname = "night-device-report";
            src = ./.;
            buildInputs = with pkgs; [
                aws-lc
                zstd
            ];
            cargoLock = {
                allowBuiltinFetchGit = true; # allows omitting cargoLock.outputHashes
                lockFile = ./Cargo.lock;
            };
            nativeBuildInputs = with pkgs; [
                pkg-config
            ];
        };
    };
}
