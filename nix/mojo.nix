# The Mojo compiler, `mojo-compiler` from Modular's conda channel: the
# `mojo` driver, its `lld`, the compiler runtime libraries and the
# precompiled standard library. Nothing else in that channel is needed to
# run `mojo build`.
{
  lib,
  stdenv,
  fetchurl,
  unzip,
  zstd,
  makeWrapper,
  autoPatchelfHook,
}:

let
  version = "1.0.0";
  # Conda subdirectory and SHA-256 of the package for each system.
  packages = {
    aarch64-darwin = {
      subdir = "osx-arm64";
      hash = "sha256-xSBUvERNhR5cOMwz55D7ARoQgEcCRKqlk1GsUFbQjFk=";
    };
    aarch64-linux = {
      subdir = "linux-aarch64";
      hash = "sha256-2hdydCxU8fj3uIPmM4sf5d5FkvLIgiINzOrmI8xmHlc=";
    };
    x86_64-linux = {
      subdir = "linux-64";
      hash = "sha256-Q5TGFG1H7HeUqaPtV3WuFY9Z+D+OGu1ZQIsXxJCYIbM=";
    };
  };
  package =
    packages.${stdenv.hostPlatform.system}
      or (throw "Modular publishes no mojo-compiler ${version} for ${stdenv.hostPlatform.system}");
in
stdenv.mkDerivation {
  pname = "mojo-compiler";
  inherit version;

  # A `.conda` file is a zip holding `info-*.tar.zst` and `pkg-*.tar.zst`.
  src = fetchurl {
    url = "https://conda.modular.com/max/${package.subdir}/mojo-compiler-${version}-release.conda";
    inherit (package) hash;
  };

  nativeBuildInputs = [
    unzip
    zstd
    makeWrapper
  ]
  ++ lib.optional stdenv.hostPlatform.isLinux autoPatchelfHook;
  # The binaries and libraries need libstdc++ and libgcc_s besides glibc.
  buildInputs = lib.optional stdenv.hostPlatform.isLinux stdenv.cc.cc.lib;

  unpackPhase = ''
    runHook preUnpack
    unzip -q "$src" 'pkg-*.tar.zst'
    mkdir pkg
    zstd -dc pkg-*.tar.zst | tar -xf - -C pkg
    runHook postUnpack
  '';

  dontConfigure = true;
  dontBuild = true;
  dontStrip = true;

  # `modular.cfg` names every path under the build prefix, a placeholder that
  # conda replaces at install time; here it becomes $out. Telemetry and crash
  # reporting are off. The compilation cache cannot live in the store, where
  # the configuration puts it, so the wrapper sets MODULAR_CACHE_DIR to
  # `modular` in the user's cache directory unless it is already set.
  installPhase = ''
    runHook preInstall
    mkdir -p $out/share
    cp -R pkg/bin pkg/lib $out/
    cp -R pkg/share/man $out/share/
    install -Dm644 pkg/share/max/modular.cfg $out/share/max/modular.cfg
    prefix=$(sed -n 's/^package_root = //p' $out/share/max/modular.cfg | head -n 1)
    substituteInPlace $out/share/max/modular.cfg --replace-fail "$prefix" "$out"
    sed -i '/^cache_dir = /d' $out/share/max/modular.cfg
    cat >> $out/share/max/modular.cfg <<EOF

    [telemetry]
    enabled = false

    [crash_reporting]
    enabled = false
    EOF
    wrapProgram $out/bin/mojo \
      --set MODULAR_HOME $out/share/max \
      --run 'export MODULAR_CACHE_DIR="''${MODULAR_CACHE_DIR:-''${XDG_CACHE_HOME:-$HOME/.cache}/modular}"'
    runHook postInstall
  '';

  meta = {
    description = "Mojo compiler and standard library";
    homepage = "https://www.modular.com/mojo";
    # The Modular Community License.
    license = lib.licenses.unfree;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    platforms = builtins.attrNames packages;
    mainProgram = "mojo";
  };
}
