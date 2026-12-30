//! Generates safe Rust wrappers from the Archicad DevKit headers.
//!
//! Only signatures that can be expressed without raw pointers are wrapped. Everything
//! left out is listed, with the reason, in `coverage.txt`.
mod doc;
mod emit;
mod model;
mod parse;

use std::path::Path;

/// Functions that parse but cannot be compiled or linked against some DevKit.
const DENY: &str = include_str!("../deny.txt");

pub struct Config<'a> {
    /// The DevKit's `Support` folder.
    pub devkit: &'a Path,
    /// Where to write `api.rs`, `api_gen.h`, `api_gen.cpp` and `coverage.txt`.
    pub out: &'a Path,
    /// Rust target triple.
    pub target: &'a str,
    /// The C++ compiler's arguments, so headers resolve the same way.
    pub clang_args: Vec<String>,
}

pub struct Summary {
    pub functions: usize,
    pub types: usize,
    pub skipped: usize,
}

pub fn generate(config: &Config) -> Result<Summary, String> {
    let inc = config.devkit.join("Inc");
    let header = config.out.join("all.cpp");
    let mut source = String::from("#include \"cpp/common.h\"\n");
    let mut extra: Vec<String> = std::fs::read_dir(&inc)
        .map_err(|e| format!("{}: {e}", inc.display()))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("ACAPI_") && n.ends_with(".h"))
        .collect();
    extra.sort();
    for name in &extra {
        source.push_str(&format!("#include \"{name}\"\n"));
    }
    write(&header, &source)?;

    let mut args = Vec::new();
    if config.target.contains("windows") {
        args.push("--driver-mode=cl".to_owned());
        args.push(format!("--target={}", config.target));
    } else {
        args.extend(["-x".to_owned(), "c++".to_owned()]);
    }
    args.extend(config.clang_args.iter().cloned());

    let deny: Vec<String> = DENY
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect();
    let model = parse::parse(&header, &inc, &args, &deny)?;
    let output = emit::emit(&model);
    write(&config.out.join("api.rs"), &output.rust)?;
    write(&config.out.join("api_gen.h"), &output.header)?;
    write(&config.out.join("api_gen.cpp"), &output.cpp)?;

    let mut coverage = format!(
        "{} functions wrapped, {} skipped\n\n",
        model.functions.len(),
        model.skipped.len()
    );
    for (name, reason) in &model.skipped {
        coverage.push_str(&format!("{name}: {reason}\n"));
    }
    write(&config.out.join("coverage.txt"), &coverage)?;
    Ok(Summary {
        functions: model.functions.len(),
        types: model.records.len(),
        skipped: model.skipped.len(),
    })
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}
