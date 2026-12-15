{
  description = "LSH-256 and LSH-512 (KS X 3262) in pure Rust";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    crane.url = "github:ipetkov/crane";
    flake-parts.url = "github:hercules-ci/flake-parts";
    devshell.url = "github:numtide/devshell";
    # Rust nightly 2026-11-12 (rustc 1.102.0-nightly 3ef0c22cd), the rev the
    # NixOS configuration of the benchmark machines pins, so the dev shell's
    # rustc is the one installed on those systems.
    fenix = {
      url = "github:nix-community/fenix/0738efb391fea6fe32c886f5bac8e8ab90af3c81";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{
      flake-parts,
      crane,
      devshell,
      ...
    }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      imports = [ devshell.flakeModule ];

      perSystem =
        {
          system,
          pkgs,
          lib,
          inputs',
          ...
        }:
        let
          toolchain = inputs'.fenix.packages.complete.withComponents [
            "cargo"
            "clippy"
            "rustc"
            "rustfmt"
            "rust-src"
          ];
          # The oldest compiler Cargo.toml supports. Raising rust-version there
          # needs the new channel's hash here.
          msrv =
            (inputs'.fenix.packages.toolchainOf {
              channel = "${(lib.importTOML ./Cargo.toml).package.rust-version}.0";
              sha256 = "sha256-qqF33vNuAdU5vua96VKVIwuc43j4EFeEXbjQ6+l4mO4=";
            }).minimalToolchain;
          shimeji = pkgs.callPackage ./nix/package.nix {
            craneLib = (crane.mkLib pkgs).overrideToolchain toolchain;
            # nixpkgs' stable rust, for the tests on a stable compiler.
            craneLibStable = crane.mkLib pkgs;
            craneLibMsrv = (crane.mkLib pkgs).overrideToolchain msrv;
          };
          env = [
            {
              name = "TYPST_FONT_PATHS";
              value = "${pkgs.gyre-fonts}/share/fonts";
            }
            {
              name = "CRYPTOPP_SRC";
              value = pkgs.fetchFromGitHub {
                name = "cryptopp-5873a73a231c95771f5bbf3466a484952fb22780";
                owner = "weidai11";
                repo = "cryptopp";
                rev = "5873a73a231c95771f5bbf3466a484952fb22780";
                hash = "sha256-o6glEAtWHIL0HbzUhyBBGfor7ZJeoHYMZ9zMYSIElpI=";
              };
            }
            {
              name = "DIGESTPP_SRC";
              value = pkgs.applyPatches {
                name = "digestpp-4beae7541f5c280389898ae6e6111028852f466a";
                src = pkgs.fetchFromGitHub {
                  owner = "kerukuro";
                  repo = "digestpp";
                  rev = "4beae7541f5c280389898ae6e6111028852f466a";
                  hash = "sha256-8MMj9Q16AtQmaBhRbqZOYaOv2R4Lk1xTmp2QIN9TpKQ=";
                };
                patches = [ ./harness/c/digestpp-rotate.patch ];
              };
            }
            {
              name = "MCRYPTO_SRC";
              value = pkgs.fetchFromGitHub {
                name = "mcrypto-7c5ba024e0aacd61ca22a5e3f6c15dfbad0c71eb";
                owner = "aelxtpt";
                repo = "mcrypto";
                rev = "7c5ba024e0aacd61ca22a5e3f6c15dfbad0c71eb";
                hash = "sha256-6Zt3iRDCCqZ31sJ/zTce3kH509TFIYIl1H9rM/wDK60=";
              };
            }
          ]
          ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin [
            {
              name = "MACOSX_DEPLOYMENT_TARGET";
              value = "14.0";
            }
            # Rust's standard library links libiconv, which nixpkgs' macOS SDK
            # leaves out.
            {
              name = "LIBRARY_PATH";
              prefix = "${lib.getLib pkgs.libiconv}/lib";
            }
          ];
          tools = with pkgs; [
            clang
            gnumake
            # go-krypto's amd64 assembly reads its IVs with aligned SSE loads
            # from Go slices; Go 1.27 places those slices' arrays at 8-byte
            # alignment and the loads fault. Go 1.26 aligns them.
            go_1_26
            # Mojo 1.0.0, for the Mojo code the harness compares against.
            (callPackage ./nix/mojo.nix { })
            # paper/analysis: medians, bootstrap intervals and figures from
            # the result files.
            (python3.withPackages (ps: [
              ps.matplotlib
              ps.numpy
            ]))
            typst
          ];
        in
        {
          # The Mojo compiler is under the Modular Community License, the only
          # package the shells take that nixpkgs does not consider free.
          _module.args.pkgs = import inputs.nixpkgs {
            inherit system;
            config.allowUnfreePredicate = pkg: lib.getName pkg == "mojo-compiler";
          };
          packages = {
            default = shimeji;
            # The dev shell's compiler, for CI jobs that need no other tool.
            rust-nightly = toolchain;
          };

          checks = {
            inherit shimeji;
          }
          // shimeji.passthru.checks;

          devshells.default = {
            inherit env;
            packages = [
              toolchain
              # fuzz/: libFuzzer targets, built with the nightly rustc's
              # sanitizers.
              pkgs.cargo-fuzz
            ]
            ++ tools;
          };
          devshells.stable = {
            inherit env;
            packages =
              (with pkgs; [
                cargo
                clippy
                rustc
                rustfmt
              ])
              ++ tools;
          };
        };
    };
}
