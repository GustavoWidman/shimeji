# The shimeji library, built with the pinned nightly, and its checks as
# `passthru.checks`. shimeji has no dependencies, so no dependency build is
# cached between them; the workspace's other members are vendored only so
# cargo can resolve Cargo.lock, and never built.
{
  lib,
  stdenv,
  craneLib,
  craneLibStable,
  craneLibMsrv,
}:
let
  root = ../.;

  src = lib.fileset.toSource {
    inherit root;
    fileset = lib.fileset.unions [
      (craneLib.fileset.commonCargoSources root)
      # tests/kat.rs reads the known-answer vectors at run time.
      ../refs/kat
      ../LICENSE
      ../readme.md
    ];
  };

  args = {
    inherit src;
    strictDeps = true;
    cargoArtifacts = null;
    cargoVendorDir = craneLib.vendorCargoDeps { inherit src; };
    cargoExtraArgs = "--locked --package shimeji";
  };

  test = args // {
    cargoTestExtraArgs = "--all-features";
  };

  # The files `cargo package` may put in the crate. Anything else, such as
  # the paper, the results or refs/, fails the check.
  packaged = ''^(\.cargo_vcs_info\.json|Cargo\.(toml|toml\.orig|lock)|LICENSE|readme\.md|src/.*\.rs)$'';
in
craneLib.buildPackage (
  args
  // {
    doCheck = false;

    passthru.checks = {
      fmt = craneLib.cargoFmt (args // { cargoExtraArgs = "--all"; });
      clippy = craneLib.cargoClippy (
        args // { cargoClippyExtraArgs = "--all-targets --all-features -- --deny warnings"; }
      );
      doc = craneLib.cargoDoc (
        args
        // {
          cargoDocExtraArgs = "--no-deps";
          RUSTDOCFLAGS = "--deny warnings";
        }
      );
      test = craneLib.cargoTest test;
      # In the dev profile, so debug assertions and overflow checks run too.
      test-stable = craneLibStable.cargoTest (
        test
        // {
          pname = "shimeji-stable";
          CARGO_PROFILE = "dev";
        }
      );
      # On the oldest compiler Cargo.toml's rust-version names.
      test-msrv = craneLibMsrv.cargoTest (
        test
        // {
          pname = "shimeji-msrv";
          CARGO_PROFILE = "dev";
        }
      );
      package = craneLib.mkCargoDerivation (
        args
        // {
          pname = "shimeji-package";
          buildPhaseCargoCommand = ''
            cargo package $cargoExtraArgs --offline --list > files
            if grep -Ev '${packaged}' files; then
              echo "cargo package includes files outside the crate" >&2
              exit 1
            fi
            cargo package $cargoExtraArgs --offline
          '';
          doInstallCargoArtifacts = false;
          installPhaseCommand = "install -D files $out/files";
        }
      );
    }
    // lib.optionalAttrs stdenv.hostPlatform.isLinux {
      # Doctests are left out: rustdoc builds them without the sanitizer.
      asan = craneLib.cargoTest (
        test
        // {
          pname = "shimeji-asan";
          CARGO_PROFILE = "dev";
          RUSTFLAGS = "-Zsanitizer=address";
          cargoTestExtraArgs = "--all-features --lib --tests --target ${stdenv.hostPlatform.rust.rustcTarget}";
        }
      );
    };

    meta = {
      description = "korea's standard hash functions, lsh-256 and lsh-512 (ks x 3262), in pure rust";
      homepage = "https://github.com/GustavoWidman/shimeji";
      license = lib.licenses.mit;
    };
  }
)
