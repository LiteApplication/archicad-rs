use std::{env, path::PathBuf};

fn main() {
    println!("cargo::rustc-check-cfg=cfg(archicad_native)");
    println!("cargo::rerun-if-env-changed=ARCHICAD_DEVKIT");
    println!("cargo::rerun-if-changed=cpp");

    // The Archicad version to build for is chosen with a `v<N>` feature.
    let versions: Vec<u32> = (25..100)
        .filter(|v| env::var_os(format!("CARGO_FEATURE_V{v}")).is_some())
        .collect();
    assert!(
        versions.len() <= 1,
        "archicad: the features {} are both enabled, but an add-on targets one Archicad version",
        versions
            .iter()
            .map(|v| format!("v{v}"))
            .collect::<Vec<_>>()
            .join(" and ")
    );

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let Some(devkit) = env::var_os("ARCHICAD_DEVKIT").map(PathBuf::from) else {
        return; // Without a DevKit only the stubs are built, so `cargo check` works anywhere.
    };
    if os != "windows" && os != "macos" {
        return;
    }
    assert!(
        devkit.join("Inc/ACAPinc.h").is_file(),
        "ARCHICAD_DEVKIT must point to the DevKit's Support folder"
    );
    println!("cargo::rustc-cfg=archicad_native");

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let Some(&version) = versions.first() else {
        panic!("archicad: enable the feature of your Archicad version, such as `v30`");
    };

    let mut includes = vec![devkit.join("Inc")];
    let mut modules: Vec<PathBuf> = std::fs::read_dir(devkit.join("Modules"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    modules.sort();
    includes.extend(modules.iter().cloned());

    // A few DevKit includes rely on Windows' case-insensitive file names.
    if os == "windows" && cfg!(not(windows)) {
        let shims = out.join("case");
        std::fs::create_dir_all(&shims).unwrap();
        for (wanted, actual) in CASE_SHIMS {
            std::fs::write(shims.join(wanted), format!("#include <{actual}>\n")).unwrap();
        }
        includes.push(shims);
    }

    // Feature areas of the core, each with its own bridge and C++ file.
    const FEATURES: [&str; 27] = [
        "main_thread",
        "autotext",
        "geolocation",
        "addons",
        "attributes",
        "databases",
        "progress",
        "body",
        "callbacks",
        "commands",
        "dialogs",
        "documentation",
        "drawing",
        "element",
        "events",
        "input",
        "integration",
        "organize",
        "preferences",
        "project",
        "properties",
        "view",
        "relations",
        "view_settings",
        "construction",
        "gdl",
        "picture",
    ];
    let bridges = FEATURES.map(|f| format!("src/{f}/bridge.rs"));
    let mut build = cxx_build::bridges(
        std::iter::once("src/native.rs").chain(bridges.iter().map(String::as_str)),
    );
    configure(&mut build, &os, version, &includes);
    build.include(&manifest);

    // Flags and include paths the C++ compiler will really use, so libclang sees the same headers.
    let compiler = build.get_compiler();
    let mut args: Vec<String> = compiler
        .args()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    for (key, value) in compiler.get_envs() {
        if key == "INCLUDE" {
            args.extend(env::split_paths(value).map(|p| format!("/imsvc{}", p.display())));
        }
    }
    for dir in &includes {
        args.push(format!("-I{}", dir.display()));
    }
    if os == "windows" && version <= 28 {
        args.push("-fms-compatibility-version=19.29".into());
    }
    let generated = archicad_codegen::generate(&archicad_codegen::Config {
        devkit: &devkit,
        out: &out,
        target: &env::var("TARGET").unwrap(),
        clang_args: args,
    })
    .unwrap_or_else(|e| panic!("generating bindings from the DevKit failed: {e}"));
    println!(
        "cargo::warning=Archicad {version}: generated {} functions and {} types ({} skipped, see {})",
        generated.functions,
        generated.types,
        generated.skipped,
        out.join("coverage.txt").display()
    );

    // The hand-written shim and the generated wrappers end up in one static library.
    let mut api = cxx_build::bridge(out.join("api.rs"));
    configure(&mut api, &os, version, &includes);
    api.include(&out)
        .file(out.join("api_gen.cpp"))
        .file(manifest.join("cpp/shim.cpp"));
    for feature in FEATURES {
        build.file(manifest.join(format!("cpp/{feature}.cpp")));
    }
    // The entry points are only referenced by Graphisoft's library, so keep every object.
    build
        .link_lib_modifier("+whole-archive")
        .compile("archicad_shim");
    api.include(&manifest).compile("archicad_api");

    if os == "windows" {
        // Lib/Win up to Archicad 26, Lib afterwards.
        let lib = devkit.join("Lib");
        let lib = if lib.join("Win").is_dir() {
            lib.join("Win")
        } else {
            lib
        };
        println!("cargo::rustc-link-search=native={}", lib.display());
        println!("cargo::rustc-link-lib=static:-bundle=ACAP_STAT");
        // What Visual Studio projects link by default.
        for system in [
            "user32", "gdi32", "winspool", "shell32", "ole32", "oleaut32", "uuid", "comdlg32",
            "advapi32",
        ] {
            println!("cargo::rustc-link-lib=dylib={system}");
        }
        for module in &modules {
            for sub in std::fs::read_dir(module).unwrap().flatten() {
                for file in std::fs::read_dir(sub.path())
                    .into_iter()
                    .flatten()
                    .flatten()
                {
                    let path = file.path();
                    if path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("lib"))
                    {
                        println!("cargo::rustc-link-search=native={}", sub.path().display());
                        // Verbatim: the DevKit mixes `.lib` and `.LIB`.
                        let name = path.file_name().unwrap().to_string_lossy().into_owned();
                        println!("cargo::rustc-link-lib=dylib:+verbatim={name}");
                    }
                }
            }
        }
    }
}

/// (name the DevKit includes, name in the Windows SDK)
const CASE_SHIMS: &[(&str, &str)] = &[
    ("ComDef.h", "comdef.h"),
    ("CommDlg.h", "commdlg.h"),
    ("Imm.h", "imm.h"),
    ("Iphlpapi.h", "iphlpapi.h"),
    ("Iptypes.h", "iptypes.h"),
    ("Mfapi.h", "mfapi.h"),
    ("Mfidl.h", "mfidl.h"),
    ("Mfobjects.h", "mfobjects.h"),
    ("Mfreadwrite.h", "mfreadwrite.h"),
    ("Process.h", "process.h"),
    ("PSAPI.h", "psapi.h"),
    ("RichEdit.h", "richedit.h"),
    ("Strsafe.h", "strsafe.h"),
    ("Tlhelp32.h", "tlhelp32.h"),
    ("UxTheme.h", "uxtheme.h"),
    ("WindowsX.h", "windowsx.h"),
    ("WinVer.h", "winver.h"),
];

fn configure(build: &mut cc::Build, os: &str, version: u32, includes: &[PathBuf]) {
    build.cpp(true).warnings(false).define("ACExtension", None);
    build.std(if version >= 29 { "c++20" } else { "c++17" });
    if os == "windows" {
        for d in ["WINDOWS", "UNICODE", "_UNICODE", "_CRT_SECURE_NO_WARNINGS"] {
            build.define(d, None);
        }
        build.define("_ITERATOR_DEBUG_LEVEL", "0");
        build.flag("/Zc:wchar_t-").flag("/EHsc");
    } else {
        build
            .define("macintosh", "1")
            .flag("-fno-constant-cfstrings")
            .flag("-fvisibility=hidden");
    }
    // Graphisoft's headers insist on the toolset they were built with: v142 up to Archicad 28.
    // clang-cl can present itself as that; with cl.exe the v142 toolset must be installed.
    if os == "windows" && version <= 28 {
        build.flag_if_supported("-fms-compatibility-version=19.29");
    }
    for dir in includes {
        build.include(dir);
    }
}
