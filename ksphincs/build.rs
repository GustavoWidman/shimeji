//! Builds one SPHINCS+ instance per parameter set, framework and hash
//! provider, each a copy of the same C code whose external symbols carry the
//! prefix `kspx_<provider>_<framework>_<set>_`.
//!
//! A framework is the reference implementation's code that builds SPHINCS+
//! out of hash calls: `x1` from `ref/`, one message per call; `x4` and `x8`
//! from `shake-avx2/` and `sha2-avx2/`, four or eight messages per call. Each
//! is assembled in its own directory under `OUT_DIR` from the vendored files
//! and `c/`, whose `params.h` and `context.h` replace the reference ones, so
//! that the vendored sources compile unchanged. Every source of every
//! instance is compiled from a generated unit that sets the instance's
//! macros and includes the source.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const COMPILER: &str = "clang";
const CFLAGS: &[&str] = &["-O3", "-fPIC", "-std=c11"];
/// Added to the `-Wall -Wextra` of `cc` for the C code in `c/`.
const WARNINGS: &[&str] = &["-Wpedantic", "-Werror"];

const SETS: &[&str] = &["128f", "128s", "192f", "192s", "256f", "256s"];

/// Files that the frameworks share, identical in `ref/`, `shake-avx2/` and
/// `sha2-avx2/`.
const SHARED: &[&str] = &[
    "address.c",
    "address.h",
    "api.h",
    "fors.h",
    "hash.h",
    "merkle.h",
    "randombytes.h",
    "sign.c",
    "thash.h",
    "utils.c",
    "utils.h",
    "wots.h",
];

struct Framework {
    name: &'static str,
    lanes: usize,
    dir: &'static str,
    files: &'static [&'static str],
}

const FRAMEWORKS: &[Framework] = &[
    Framework {
        name: "x1",
        lanes: 1,
        dir: "ref",
        files: &[
            "fors.c",
            "merkle.c",
            "utilsx1.c",
            "utilsx1.h",
            "wots.c",
            "wotsx1.c",
            "wotsx1.h",
        ],
    },
    Framework {
        name: "x4",
        lanes: 4,
        dir: "shake-avx2",
        files: &[
            "fors.c",
            "hashx4.h",
            "merkle.c",
            "thashx4.h",
            "utilsx4.c",
            "utilsx4.h",
            "wots.c",
            "wotsx4.h",
        ],
    },
    Framework {
        name: "x8",
        lanes: 8,
        dir: "sha2-avx2",
        files: &[
            "fors.c",
            "hashx8.h",
            "merkle.c",
            "thashx8.h",
            "utilsx8.c",
            "utilsx8.h",
            "wots.c",
            "wotsx8.h",
        ],
    },
];

/// The hash layer in `c/`, compiled into every instance with warnings on.
const HASH_LAYER: &[&str] = &["hash.c", "thash.c"];
const HASH_LAYER_LANES: &str = "thashx.c";
const HEADERS: &[&str] = &["context.h", "params.h", "provider.h"];

struct Provider {
    /// The symbol prefix of its functions, `kspx_<symbol>_h256_init` and so on.
    symbol: &'static str,
    /// The variant of `ksphincs::Hash`.
    variant: &'static str,
    /// Block lengths of h256 and h512.
    blocks: (usize, usize),
    /// Built only into frameworks that hash several messages per call.
    lanes_only: bool,
    /// Built only for this target architecture, if any.
    arch: Option<&'static str>,
    /// The KISA code it calls, if it is a KISA provider.
    kisa: Option<Kisa>,
}

/// The code of a KISA provider: for each of LSH-256 and LSH-512, one of
/// KISA's variants, its directory under `refs/kisa/lsh256/` or
/// `refs/kisa/lsh512/`, and the flags it is compiled with besides `CFLAGS`.
struct Kisa {
    lsh256: (&'static str, &'static [&'static str]),
    lsh512: (&'static str, &'static [&'static str]),
}

const PROVIDERS: &[Provider] = &[
    Provider {
        symbol: "sha2",
        variant: "Sha2",
        blocks: (64, 128),
        lanes_only: false,
        arch: None,
        kisa: None,
    },
    Provider {
        symbol: "kisa",
        variant: "KisaRef",
        blocks: (128, 256),
        lanes_only: false,
        arch: None,
        kisa: Some(Kisa {
            lsh256: ("ref", &[]),
            lsh512: ("ref", &[]),
        }),
    },
    Provider {
        symbol: "kisa_simd",
        variant: "KisaSimd",
        blocks: (128, 256),
        lanes_only: false,
        arch: Some("x86_64"),
        kisa: Some(Kisa {
            lsh256: ("ssse3", &["-mssse3"]),
            lsh512: ("avx2", &["-mavx2"]),
        }),
    },
    Provider {
        symbol: "shimeji",
        variant: "Shimeji",
        blocks: (128, 256),
        lanes_only: false,
        arch: None,
        kisa: None,
    },
    Provider {
        symbol: "shimeji_batch",
        variant: "ShimejiBatch",
        blocks: (128, 256),
        lanes_only: true,
        arch: None,
        kisa: None,
    },
];

const SHA2_FUNCTIONS: &[&str] = &[
    "sha256_inc_init",
    "sha256_inc_blocks",
    "sha256_inc_finalize",
    "sha256",
    "sha512_inc_init",
    "sha512_inc_blocks",
    "sha512_inc_finalize",
    "sha512",
];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.parent().unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let providers: Vec<&Provider> = PROVIDERS
        .iter()
        .filter(|provider| provider.arch.is_none_or(|needs| needs == arch))
        .collect();
    let spx = root.join("refs/sphincsplus");
    let c = manifest.join("c");
    for path in [
        &c,
        &spx,
        &root.join("refs/kisa"),
        &root.join("refs/fetch.sh"),
    ] {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    println!("cargo::rerun-if-changed=build.rs");

    let mut info = String::new();
    writeln!(info, "cc: {}", first_line(COMPILER, &["--version"])).unwrap();
    writeln!(
        info,
        "rustc: {}",
        first_line(&env::var("RUSTC").unwrap(), &["-V"])
    )
    .unwrap();
    let rustflags = env::var("CARGO_ENCODED_RUSTFLAGS")
        .unwrap_or_default()
        .replace('\x1f', " ");
    writeln!(info, "rustflags: {rustflags}").unwrap();
    writeln!(info, "rust profile: {}", release_profile(root)).unwrap();
    writeln!(info, "sphincsplus: {}", sphincsplus_commit(root)).unwrap();

    let mut vendored = build();
    vendored.warnings(false);
    let mut ours = build();
    for flag in WARNINGS {
        ours.flag(flag);
    }
    let mut instances = String::new();
    let mut externs = String::new();
    for framework in FRAMEWORKS {
        let dir = assemble(framework, &spx, &c, &out);
        for (index, set) in SETS.iter().enumerate() {
            for provider in &providers {
                if provider.lanes_only && framework.lanes == 1 {
                    continue;
                }
                let prefix = format!("kspx_{}_{}_{set}_", provider.symbol, framework.name);
                let units = out.join("units").join(&prefix);
                fs::create_dir_all(&units).unwrap();
                let defines = format!(
                    "#define KSPX_PREFIX {prefix}\n\
                     #define KSPX_HASH {}\n\
                     #define KSPX_PARAMS_FILE \"{}\"\n\
                     #define KSPX_BLOCK256 {}\n\
                     #define KSPX_BLOCK512 {}\n\
                     #define KSPX_LANES {}\n",
                    provider.symbol,
                    spx.join(format!("ref/params/params-sphincs-sha2-{set}.h"))
                        .display(),
                    provider.blocks.0,
                    provider.blocks.1,
                    framework.lanes,
                );
                let sources = SHARED
                    .iter()
                    .chain(framework.files)
                    .filter(|file| file.ends_with(".c"));
                for source in sources {
                    vendored.file(unit(&units, &defines, &dir, source));
                }
                let lanes = (framework.lanes > 1).then_some(HASH_LAYER_LANES);
                for source in HASH_LAYER.iter().copied().chain(lanes) {
                    ours.file(unit(&units, &defines, &dir, source));
                }
                instance(
                    &mut instances,
                    &mut externs,
                    &prefix,
                    provider,
                    framework,
                    index,
                );
            }
        }
    }
    writeln!(info, "cflags sphincsplus: {}", command_line(&vendored)).unwrap();
    writeln!(info, "cflags hash layer: {}", command_line(&ours)).unwrap();
    vendored.compile("ksphincs_frameworks");
    ours.compile("ksphincs_hash");

    for provider in &providers {
        if let Some(code) = &provider.kisa {
            kisa(root, &c, &out, provider.symbol, code, &mut info);
        }
    }
    sha2(&spx, &c, &out, &mut info);

    fs::write(
        out.join("instances.rs"),
        format!(
            "unsafe extern \"C\" {{\n{externs}}}\n\n\
             static INSTANCES: &[Instance] = &[\n{instances}];\n"
        ),
    )
    .unwrap();
    fs::write(out.join("build-info.txt"), info).unwrap();
}

fn build() -> cc::Build {
    let mut build = cc::Build::new();
    build.compiler(COMPILER).no_default_flags(true);
    for flag in CFLAGS {
        build.flag(flag);
    }
    build
}

/// Copies the framework's vendored files and the replacements from `c/` into
/// one directory, where every `#include "..."` of the sources finds them.
fn assemble(framework: &Framework, spx: &Path, c: &Path, out: &Path) -> PathBuf {
    let dir = out.join(framework.name);
    fs::create_dir_all(&dir).unwrap();
    let vendored = SHARED.iter().map(|file| spx.join("ref").join(file)).chain(
        framework
            .files
            .iter()
            .map(|file| spx.join(framework.dir).join(file)),
    );
    let ours = HEADERS
        .iter()
        .chain(HASH_LAYER)
        .chain([&HASH_LAYER_LANES])
        .map(|file| c.join(file));
    for source in vendored.chain(ours) {
        fs::copy(&source, dir.join(source.file_name().unwrap())).unwrap();
    }
    dir
}

fn unit(units: &Path, defines: &str, dir: &Path, source: &str) -> PathBuf {
    let path = units.join(source);
    let text = format!("{defines}#include \"{}\"\n", dir.join(source).display());
    fs::write(&path, text).unwrap();
    path
}

fn instance(
    instances: &mut String,
    externs: &mut String,
    prefix: &str,
    provider: &Provider,
    framework: &Framework,
    set: usize,
) {
    writeln!(
        externs,
        "    fn {prefix}crypto_sign_seed_keypair(pk: *mut u8, sk: *mut u8, seed: *const u8) -> c_int;\n    \
         fn {prefix}crypto_sign_signature(sig: *mut u8, siglen: *mut usize, m: *const u8, mlen: usize, sk: *const u8) -> c_int;\n    \
         fn {prefix}crypto_sign_verify(sig: *const u8, siglen: usize, m: *const u8, mlen: usize, pk: *const u8) -> c_int;"
    )
    .unwrap();
    writeln!(
        instances,
        "    Instance {{\n        \
         hash: Hash::{},\n        \
         framework: Framework::{},\n        \
         params: &PARAMS[{set}],\n        \
         seed_keypair: {prefix}crypto_sign_seed_keypair,\n        \
         signature: {prefix}crypto_sign_signature,\n        \
         verify: {prefix}crypto_sign_verify,\n    \
         }},",
        provider.variant,
        framework.name.to_uppercase(),
    )
    .unwrap();
}

/// KISA's LSH-256 and LSH-512 in the variants that `code` names, each
/// compiled with its flags and renamed as `harness/build.rs` renames them, to
/// `kspx_<symbol>_lsh256_init` and so on, and the provider `symbol` over them,
/// `c/provider_kisa.c` compiled with their `lsh.h`.
fn kisa(root: &Path, c: &Path, out: &Path, symbol: &str, code: &Kisa, info: &mut String) {
    let lsh256 = root.join("refs/kisa/lsh256").join(code.lsh256.0);
    let lsh512 = root.join("refs/kisa/lsh512").join(code.lsh512.0);
    for (family, dir, flags) in [
        ("lsh256", &lsh256, code.lsh256.1),
        ("lsh512", &lsh512, code.lsh512.1),
    ] {
        let mut build = build();
        build.warnings(false);
        for flag in flags {
            build.flag(flag);
        }
        let mut unit = String::new();
        for function in ["init", "update", "final", "digest"] {
            writeln!(
                unit,
                "#define {family}_{function} kspx_{symbol}_{family}_{function}"
            )
            .unwrap();
        }
        writeln!(unit, "#include \"{}\"", dir.join("lsh-impl.c").display()).unwrap();
        let file = out.join(format!("kspx_{symbol}_{family}.c"));
        fs::write(&file, unit).unwrap();
        build.file(file);
        writeln!(info, "cflags {symbol} {family}: {}", command_line(&build)).unwrap();
        build.compile(&format!("ksphincs_{symbol}_{family}"));
    }

    // The provider includes lsh.h, which defines both contexts, from its own
    // directory, so that no source path reaches the flags; a unit there sets
    // the provider and includes it. Each family's code is compiled with the
    // lsh.h and lsh_def.h of its own directory, and the provider must see the
    // contexts that both were compiled with. KISA ships the same two files
    // for both families of a variant, and for all of its x86 variants, sse2,
    // ssse3 and avx2, so the provider takes LSH-256's, once the build has
    // checked that LSH-512's are the same.
    for header in ["lsh.h", "lsh_def.h"] {
        assert!(
            fs::read(lsh256.join(header)).unwrap() == fs::read(lsh512.join(header)).unwrap(),
            "{symbol}: {} and {} differ",
            lsh256.join(header).display(),
            lsh512.join(header).display(),
        );
    }
    let dir = out.join(format!("provider_{symbol}"));
    fs::create_dir_all(&dir).unwrap();
    for source in [
        lsh256.join("lsh.h"),
        lsh256.join("lsh_def.h"),
        c.join("provider.h"),
        c.join("provider_kisa.c"),
    ] {
        fs::copy(&source, dir.join(source.file_name().unwrap())).unwrap();
    }
    let unit = dir.join(format!("kspx_provider_{symbol}.c"));
    fs::write(
        &unit,
        format!("#define KSPX_HASH {symbol}\n#include \"provider_kisa.c\"\n"),
    )
    .unwrap();
    let mut provider = build_ours();
    provider.file(unit);
    writeln!(
        info,
        "cflags {symbol} provider: {}",
        command_line(&provider)
    )
    .unwrap();
    provider.compile(&format!("ksphincs_provider_{symbol}"));
}

/// The reference implementation's SHA-256 and SHA-512, with the functions
/// the sha2 provider calls renamed to `kspx_sha256_inc_init` and so on. The
/// file's `mgf1_*` and `seed_state` come along, unused, under the prefix
/// `kspx_sha2_`, and the `u32_to_bytes` they call is defined here.
fn sha2(spx: &Path, c: &Path, out: &Path, info: &mut String) {
    let mut unit = String::new();
    for function in SHA2_FUNCTIONS {
        writeln!(unit, "#define {function} kspx_{function}").unwrap();
    }
    let reference = spx.join("ref");
    writeln!(
        unit,
        "#define PARAMS sphincs-sha2-256f\n\
         #include \"{params}\"\n\
         #undef SPX_NAMESPACE\n\
         #define SPX_NAMESPACE(s) kspx_sha2_##s\n\
         #include \"{source}\"\n\
         void u32_to_bytes(unsigned char *out, uint32_t in)\n{{\n    \
         out[0] = (unsigned char)(in >> 24);\n    \
         out[1] = (unsigned char)(in >> 16);\n    \
         out[2] = (unsigned char)(in >> 8);\n    \
         out[3] = (unsigned char)in;\n}}",
        params = reference.join("params.h").display(),
        source = reference.join("sha2.c").display(),
    )
    .unwrap();
    let file = out.join("kspx_sha2.c");
    fs::write(&file, unit).unwrap();
    let mut build = build();
    build.warnings(false).file(file);
    writeln!(info, "cflags sha2: {}", command_line(&build)).unwrap();
    build.compile("ksphincs_sha2");

    let mut provider = build_ours();
    provider.file(c.join("provider_sha2.c"));
    writeln!(info, "cflags sha2 provider: {}", command_line(&provider)).unwrap();
    provider.compile("ksphincs_provider_sha2");
}

fn build_ours() -> cc::Build {
    let mut build = build();
    for flag in WARNINGS {
        build.flag(flag);
    }
    build
}

fn sphincsplus_commit(root: &Path) -> String {
    let fetch = fs::read_to_string(root.join("refs/fetch.sh")).unwrap();
    let commit = fetch
        .lines()
        .find_map(|line| line.strip_prefix("sphincsplus="))
        .expect("refs/fetch.sh pins sphincsplus");
    format!("https://github.com/sphincs/sphincsplus {commit}")
}

fn first_line(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output().unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn command_line(build: &cc::Build) -> String {
    let tool = build.get_compiler();
    let args: Vec<_> = tool
        .args()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    args.join(" ")
}

fn release_profile(root: &Path) -> String {
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    println!(
        "cargo::rerun-if-changed={}",
        root.join("Cargo.toml").display()
    );
    let settings: Vec<_> = manifest
        .lines()
        .skip_while(|line| line.trim() != "[profile.release]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let profile = env::var("PROFILE").unwrap();
    let opt = env::var("OPT_LEVEL").unwrap();
    match profile.as_str() {
        "release" => format!("release, opt-level = {opt}, {}", settings.join(", ")),
        _ => format!("{profile}, opt-level = {opt}"),
    }
}
