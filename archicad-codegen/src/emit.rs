//! Turns a [`Model`] into a cxx bridge (Rust) and its C++ side.
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write;

use crate::doc::{self, Links};
use crate::model::*;

pub struct Output {
    pub rust: String,
    pub header: String,
    pub cpp: String,
}

#[derive(Default)]
struct Emitter {
    /// Declarations inside the bridge's `extern "C++"` block.
    bridge: String,
    /// `impl` blocks giving the opaque types their methods.
    methods: String,
    header: String,
    cpp: String,
    links: Links,
}

impl Emitter {
    /// A `#[doc]` attribute line, or nothing.
    fn doc(&self, indent: &str, doc: &str) -> String {
        attribute(indent, &doc::link(doc, &self.links))
    }

    /// Adds one C++ function to the bridge, the header and the source at once.
    fn function(
        &mut self,
        name: &str,
        rust_params: &str,
        rust_ret: &str,
        cpp_params: &str,
        cpp_ret: &str,
        body: &str,
    ) {
        let arrow = if rust_ret.is_empty() {
            String::new()
        } else {
            format!(" -> {rust_ret}")
        };
        writeln!(self.bridge, "        fn {name}({rust_params}){arrow};").unwrap();
        writeln!(self.header, "{cpp_ret} {name}({cpp_params});").unwrap();
        writeln!(self.cpp, "{cpp_ret} {name}({cpp_params}) {{\n{body}}}\n").unwrap();
    }
}

const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "union", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// A valid Rust and C++ identifier: no keywords, no double underscores.
fn ident(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if !(c == '_' && out.ends_with('_')) {
            out.push(c);
        }
    }
    if KEYWORDS.contains(&out.as_str()) {
        out.push('_');
    }
    // `ACAPI_3D_*` on older DevKits.
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn snake(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let boundary = c.is_ascii_uppercase()
            && i > 0
            && (chars[i - 1].is_ascii_lowercase()
                || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase())
                    && chars[i - 1].is_ascii_alphanumeric());
        if boundary {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    ident(&out)
}

fn unique(base: String, used: &mut HashSet<String>) -> String {
    let mut name = base.clone();
    let mut n = 2;
    while !used.insert(name.clone()) {
        name = format!("{base}_{n}");
        n += 1;
    }
    name
}

/// Names the bridge uses itself, which a DevKit type therefore cannot take.
const RESERVED: &[&str] = &[
    "ArcGuid",
    "Box",
    "CxxString",
    "CxxVector",
    "Guid",
    "Option",
    "Pin",
    "Result",
    "Self",
    "SharedPtr",
    "String",
    "UniquePtr",
    "Vec",
    "WeakPtr",
    "str",
];

/// The name of a DevKit type or constant in Rust: inside `api`, the prefix says nothing.
/// Where the rest would not be a usable name (`API_3D…`, `API_Box`), the C++ name stays.
fn rust_name(cpp: &str) -> String {
    let rest = cpp
        .strip_prefix("API_")
        // `APIErrCodes` and the like.
        .or_else(|| {
            cpp.strip_prefix("API")
                .filter(|r| r.starts_with(|c: char| c.is_ascii_uppercase()))
        });
    match rest {
        Some(rest)
            if rest.starts_with(|c: char| c.is_ascii_alphabetic())
                && !RESERVED.contains(&rest)
                && !KEYWORDS.contains(&rest) =>
        {
            ident(rest)
        }
        _ => ident(cpp),
    }
}

/// Constants lose `API_` only: prefixes like `APIERR_` tell their families apart.
fn value_name(cpp: &str) -> String {
    match cpp.strip_prefix("API_") {
        Some(_) => rust_name(cpp),
        None => ident(cpp),
    }
}

/// Optional `GS::UniString *` inputs for which an empty string becomes a null pointer, so
/// that the DevKit's default applies: (function, parameter).
const EMPTY_IS_NULL: &[(&str, &str)] = &[
    ("ACAPI_Dialog_SaveLibPartFileDialog", "dialogTitle"),
    ("ACAPI_Dialog_SaveLibPartFileDialog", "dialogTypeStr"),
];

/// What the header's documentation gets wrong about the wrapper: (function, note).
const NOTES: &[(&str, &str)] = &[
    (
        "ACAPI_Dialog_SaveLibPartFileDialog",
        "An empty `dialogTitle` or `dialogTypeStr` leaves the default.",
    ),
    (
        "ACAPI_ProjectOperation_SaveAsModuleFile",
        "An empty `elemHead` is passed as an empty list, not as a null pointer, so it does not \
         stand for the current selection: list the elements to save.",
    ),
];

/// A `#[doc]` attribute line, or nothing.
fn attribute(indent: &str, doc: &str) -> String {
    if doc.is_empty() {
        String::new()
    } else {
        format!("{indent}#[doc = {doc:?}]\n")
    }
}

fn with_cpp_name(doc: &str, name: &str) -> String {
    let line = format!("C++: `{name}`");
    if doc.is_empty() {
        line
    } else {
        format!("{doc}\n\n{line}")
    }
}

/// Rust type and C++ type of a parameter.
fn param_types(ty: &Ty, out: bool) -> (String, String) {
    let (rust, cpp) = match ty {
        Ty::Scalar(s) if out => (format!("&mut {}", s.rust()), format!("{} &", s.cpp())),
        Ty::Scalar(s) => (s.rust(), s.cpp()),
        Ty::Guid if out => ("&mut ArcGuid".into(), "ArcGuid &".into()),
        Ty::Guid => ("&ArcGuid".into(), "const ArcGuid &".into()),
        Ty::UniString | Ty::Location if out => ("&mut String".into(), "rust::String &".into()),
        Ty::UniString | Ty::Location => ("&str".into(), "rust::Str".into()),
        Ty::LocationArray if out => (
            "&mut Vec<String>".into(),
            "rust::Vec<rust::String> &".into(),
        ),
        Ty::LocationArray => (
            "&Vec<String>".into(),
            "const rust::Vec<rust::String> &".into(),
        ),
        Ty::Record(r) if out => (format!("Pin<&mut {}>", rust_name(r)), format!("::{r} &")),
        Ty::Record(r) => (format!("&{}", rust_name(r)), format!("const ::{r} &")),
        Ty::GuidArray if out => ("&mut Vec<ArcGuid>".into(), "rust::Vec<ArcGuid> &".into()),
        Ty::GuidArray => ("&Vec<ArcGuid>".into(), "const rust::Vec<ArcGuid> &".into()),
        Ty::RecordArray(r) if out => (
            format!("Pin<&mut CxxVector<{}>>", rust_name(r)),
            format!("std::vector<::{r}> &"),
        ),
        Ty::RecordArray(r) => (
            format!("&CxxVector<{}>", rust_name(r)),
            format!("const std::vector<::{r}> &"),
        ),
        Ty::CStr => ("&str".into(), "rust::Str".into()),
        Ty::CharBuffer(_) => ("&mut String".into(), "rust::String &".into()),
        Ty::Allocated { element, .. } => match &**element {
            Ty::Record(r) => return param_types(&Ty::RecordArray(r.clone()), true),
            Ty::Scalar(s) => (
                format!("&mut Vec<{}>", s.rust()),
                format!("rust::Vec<{}> &", s.cpp()),
            ),
            _ => unreachable!("only structs and numbers are parsed"),
        },
        Ty::Filled { record, .. } => {
            return param_types(&Ty::RecordArray(record.clone()), true);
        }
        Ty::Container(..) => unreachable!("spread over several parameters"),
        Ty::Null | Ty::Count => unreachable!("has no parameter in the wrapper"),
        Ty::OptionalScalar(_) => unreachable!("spread over two parameters"),
    };
    (rust, cpp)
}

/// The parameters one element of a container is spread over: (name, type).
fn columns(shape: &Shape, name: &str) -> Vec<(String, Ty)> {
    match shape {
        Shape::Value(ty) => vec![(name.into(), ty.clone())],
        Shape::GsGuid => vec![(name.into(), Ty::Guid)],
        Shape::Pair(a, b) => [
            columns(a, &format!("{name}_first")),
            columns(b, &format!("{name}_second")),
        ]
        .concat(),
        Shape::Fixed(e, size) => (0..*size)
            .flat_map(|i| columns(e, &format!("{name}_{i}")))
            .collect(),
        // Nested arrays are concatenated, with their lengths beside them.
        Shape::Array(e) => {
            let size = Scalar::Int {
                bits: 32,
                signed: false,
            };
            let sizes = (format!("{name}_sizes"), Ty::Scalar(size));
            std::iter::once(sizes).chain(columns(e, name)).collect()
        }
        Shape::Set(_) | Shape::Table(..) | Shape::Optional(_) => {
            unreachable!("never parsed as an element")
        }
    }
}

/// The parameters of a whole container, one vector each.
fn rows(shape: &Shape, name: &str) -> Vec<(String, Ty)> {
    match shape {
        Shape::Array(e) | Shape::Set(e) => columns(e, name),
        Shape::Table(k, v) => [
            columns(k, &format!("{name}_keys")),
            columns(v, &format!("{name}_values")),
        ]
        .concat(),
        _ => unreachable!("not passed as vectors"),
    }
}

/// Rust type and C++ type of the vector holding one column.
fn column_types(ty: &Ty, out: bool) -> (String, String) {
    match ty {
        Ty::Scalar(s) if out => (
            format!("&mut Vec<{}>", s.rust()),
            format!("rust::Vec<{}> &", s.cpp()),
        ),
        Ty::Scalar(s) => (
            format!("&Vec<{}>", s.rust()),
            format!("const rust::Vec<{}> &", s.cpp()),
        ),
        Ty::Guid => param_types(&Ty::GuidArray, out),
        // Paths and strings both cross as `String`.
        Ty::UniString => param_types(&Ty::LocationArray, out),
        Ty::Record(r) => param_types(&Ty::RecordArray(r.clone()), out),
        _ => unreachable!("not a column"),
    }
}

/// C++ appending one element to its columns, in the order of [`columns`].
fn push_element(
    shape: &Shape,
    value: &str,
    columns: &mut impl Iterator<Item = String>,
    depth: usize,
    code: &mut String,
) {
    let mut column = || columns.next().expect("one column per value");
    match shape {
        Shape::Value(ty) => {
            let value = match ty {
                Ty::Scalar(s) => format!("static_cast<{}>({value})", s.cpp()),
                Ty::Guid => format!("arc::fromApi({value})"),
                Ty::UniString => format!("arc::str({value})"),
                _ => value.to_owned(),
            };
            writeln!(code, "        {}.push_back({value});", column()).unwrap();
        }
        Shape::GsGuid => writeln!(
            code,
            "        {}.push_back(arc::fromApi(GSGuid2APIGuid({value})));",
            column()
        )
        .unwrap(),
        Shape::Pair(a, b) => {
            push_element(a, &format!("{value}.first"), columns, depth, code);
            push_element(b, &format!("{value}.second"), columns, depth, code);
        }
        Shape::Fixed(e, size) => {
            for i in 0..*size {
                push_element(e, &format!("arc::at({value}, {i})"), columns, depth, code);
            }
        }
        Shape::Array(e) => {
            writeln!(code, "        {}.push_back({value}.GetSize());", column()).unwrap();
            let item = format!("v{}", depth + 1);
            writeln!(code, "        for (const auto &{item} : {value}) {{").unwrap();
            push_element(e, &item, columns, depth + 1, code);
            code.push_str("        }\n");
        }
        Shape::Set(_) | Shape::Table(..) | Shape::Optional(_) => {
            unreachable!("never parsed as an element")
        }
    }
}

/// C++ for the DevKit's value of an input element.
fn read_element(shape: &Shape, value: &str) -> String {
    match shape {
        Shape::Value(Ty::Scalar(Scalar::Enum(en))) => format!("static_cast<{en}>({value})"),
        Shape::Value(Ty::Guid) => format!("arc::toApi({value})"),
        Shape::Value(Ty::UniString) => format!("arc::uni({value})"),
        Shape::GsGuid => format!("APIGuid2GSGuid(arc::toApi({value}))"),
        _ => value.to_owned(),
    }
}

fn wrap_function(e: &mut Emitter, f: &Function, name: &str) {
    let mut rust_params = Vec::new();
    let mut cpp_params = Vec::new();
    let mut before = String::new();
    let mut after = String::new();
    let mut call = Vec::new();
    let mut used = HashSet::new();
    // Whether some container holds containers.
    let mut nested = false;
    for (i, p) in f.params.iter().enumerate() {
        if p.ty == Ty::Null {
            call.push("nullptr".to_owned());
            continue;
        }
        if p.ty == Ty::Count {
            writeln!(before, "    {} t{i} = 0;", p.spelling).unwrap();
            call.push(format!("&t{i}"));
            continue;
        }
        if let Ty::OptionalScalar(s) = &p.ty {
            let has = unique(ident(&format!("has_{}", p.name)), &mut used);
            rust_params.push(format!("{has}: bool"));
            rust_params.push(format!(
                "{}: {}",
                unique(ident(&p.name), &mut used),
                s.rust()
            ));
            cpp_params.push(format!("bool a{i}_0"));
            cpp_params.push(format!("{} a{i}_1", s.cpp()));
            writeln!(
                before,
                "    const {0} t{i} = static_cast<{0}>(a{i}_1);",
                p.spelling
            )
            .unwrap();
            call.push(format!("a{i}_0 ? &t{i} : nullptr"));
            continue;
        }
        if let Ty::Container(shape, spelling) = &p.ty {
            writeln!(before, "    {spelling} t{i};").unwrap();
            call.push(format!("{}t{i}", if p.pointer { "&" } else { "" }));
            if let Shape::Optional(value) = &**shape {
                let Shape::Value(record) = &**value else {
                    unreachable!("only optional structs are parsed")
                };
                let (rust, cpp) = param_types(record, true);
                let has = unique(ident(&format!("has_{}", p.name)), &mut used);
                rust_params.push(format!("{has}: &mut bool"));
                rust_params.push(format!("{}: {rust}", unique(ident(&p.name), &mut used)));
                cpp_params.push(format!("bool &a{i}_0"));
                cpp_params.push(format!("{cpp} a{i}_1"));
                writeln!(
                    after,
                    "    a{i}_0 = t{i}.has_value();\n    if (t{i}) a{i}_1 = *t{i};"
                )
                .unwrap();
                continue;
            }
            let mut vectors = Vec::new();
            for (j, (column, ty)) in rows(shape, &p.name).into_iter().enumerate() {
                let (rust, cpp) = column_types(&ty, p.out);
                nested |= column.ends_with("_sizes");
                rust_params.push(format!("{}: {rust}", unique(ident(&column), &mut used)));
                cpp_params.push(format!("{cpp} a{i}_{j}"));
                vectors.push(format!("a{i}_{j}"));
            }
            if p.out {
                for vector in &vectors {
                    writeln!(after, "    {vector}.clear();").unwrap();
                }
                let mut columns = vectors.into_iter();
                let mut body = String::new();
                match &**shape {
                    Shape::Array(e) | Shape::Set(e) => {
                        push_element(e, "v", &mut columns, 0, &mut body)
                    }
                    Shape::Table(k, v) => {
                        push_element(k, "arc::deref(v.key)", &mut columns, 0, &mut body);
                        push_element(v, "arc::deref(v.value)", &mut columns, 0, &mut body);
                    }
                    _ => unreachable!("not passed as vectors"),
                }
                writeln!(after, "    for (const auto &v : t{i}) {{\n{body}    }}").unwrap();
            } else {
                match &**shape {
                    Shape::Array(e) => writeln!(
                        before,
                        "    for (const auto &v : a{i}_0) t{i}.Push({});",
                        read_element(e, "v")
                    )
                    .unwrap(),
                    Shape::Set(e) => writeln!(
                        before,
                        "    for (const auto &v : a{i}_0) t{i}.Add({});",
                        read_element(e, "v")
                    )
                    .unwrap(),
                    Shape::Table(k, v) => writeln!(
                        before,
                        "    arc::sameSize(a{i}_0.size(), a{i}_1.size());\n    for (std::size_t n = 0; n < a{i}_0.size(); ++n) t{i}.Add({}, {});",
                        read_element(k, &format!("a{i}_0[n]")),
                        read_element(v, &format!("a{i}_1[n]"))
                    )
                    .unwrap(),
                    _ => unreachable!("only flat containers are inputs"),
                }
            }
            continue;
        }
        let (rust, cpp) = param_types(&p.ty, p.out);
        rust_params.push(format!("{}: {rust}", unique(ident(&p.name), &mut used)));
        cpp_params.push(format!("{cpp} a{i}"));
        let t = format!("t{i}");
        let address = if p.pointer { "&" } else { "" };
        let constness = if p.out { "" } else { "const " };
        // Most arguments are converted into a local, which is what gets passed on.
        let mut local = |init: String| {
            writeln!(before, "    {init}").unwrap();
            format!("{address}{t}")
        };
        let argument = match &p.ty {
            Ty::Scalar(s) if p.pointer || p.out => {
                if p.out {
                    writeln!(after, "    a{i} = static_cast<{}>({t});", s.cpp()).unwrap();
                }
                // Not const: some inputs are declared as plain pointers.
                local(format!("{0} {t} = static_cast<{0}>(a{i});", p.spelling))
            }
            Ty::Scalar(Scalar::Enum(en)) => format!("static_cast<{en}>(a{i})"),
            Ty::Scalar(_) => format!("a{i}"),
            Ty::Guid => {
                if p.out {
                    writeln!(after, "    a{i} = arc::fromApi({t});").unwrap();
                }
                local(format!("API_Guid {t} = arc::toApi(a{i});"))
            }
            Ty::UniString => {
                if p.out {
                    writeln!(after, "    a{i} = arc::str({t});").unwrap();
                }
                // Not const: some inputs are declared `GS::UniString *`.
                let address = local(format!("GS::UniString {t} = arc::uni(a{i});"));
                if EMPTY_IS_NULL.contains(&(f.name.as_str(), p.name.as_str())) {
                    format!("a{i}.empty() ? nullptr : {address}")
                } else {
                    address
                }
            }
            Ty::CStr => {
                local(format!("const std::string {t}(a{i}.data(), a{i}.size());"));
                format!("{t}.c_str()")
            }
            Ty::CharBuffer(size) => {
                writeln!(
                    after,
                    "    a{i} = rust::String::lossy({t}, strnlen({t}, sizeof {t}));"
                )
                .unwrap();
                local(format!("char {t}[{size}] = {{}};"));
                t.clone()
            }
            Ty::Container(..) | Ty::OptionalScalar(_) | Ty::Null | Ty::Count => {
                unreachable!("skipped above")
            }
            Ty::Allocated { handle, .. } => {
                let (stars, data, size, kill) = if *handle {
                    (
                        "**",
                        format!("(*{t})"),
                        format!("BMGetHandleSize(reinterpret_cast<GSHandle>({t}))"),
                        format!("BMKillHandle(reinterpret_cast<GSHandle *>(&{t}))"),
                    )
                } else {
                    (
                        "*",
                        t.clone(),
                        format!("BMGetPtrSize(reinterpret_cast<GSPtr>({t}))"),
                        format!("BMKillPtr(reinterpret_cast<GSPtr *>(&{t}))"),
                    )
                };
                // The block bounds the length, whatever the DevKit reports.
                let bound = f
                    .params
                    .iter()
                    .position(|p| p.ty == Ty::Count)
                    .map(|c| {
                        format!(
                            "        if (static_cast<std::size_t>(t{c}) < n) n = static_cast<std::size_t>(t{c});\n"
                        )
                    })
                    .unwrap_or_default();
                writeln!(
                    after,
                    "    a{i}.clear();\n    if ({t} != nullptr) {{\n        std::size_t n = static_cast<std::size_t>({size}) / sizeof *{data};\n{bound}        for (std::size_t k = 0; k < n; ++k) a{i}.push_back({data}[k]);\n        {kill};\n    }}"
                )
                .unwrap();
                local(format!("{} {stars}{t} = nullptr;", p.spelling))
            }
            Ty::Filled {
                record,
                size,
                count,
            } => {
                let filled = f
                    .params
                    .iter()
                    .position(|p| p.name == *count)
                    .expect("the count is a parameter");
                writeln!(before, "    std::vector<::{record}> {t}({size});").unwrap();
                writeln!(
                    after,
                    "    a{i}.clear();\n    for (std::size_t k = 0; k < {t}.size() && static_cast<std::int64_t>(k) < static_cast<std::int64_t>(t{filled}); ++k) a{i}.push_back({t}[k]);"
                )
                .unwrap();
                format!("{t}.data()")
            }
            Ty::Location => {
                if p.out {
                    writeln!(after, "    a{i} = arc::path({t});").unwrap();
                }
                local(format!(
                    "{constness}IO::Location {t} = arc::location(a{i});"
                ))
            }
            Ty::LocationArray => {
                if p.out {
                    writeln!(after, "    a{i}.clear();\n    for (const IO::Location &l : {t}) a{i}.push_back(arc::path(l));").unwrap();
                }
                writeln!(before, "    GS::Array<IO::Location> {t};\n    for (const rust::String &s : a{i}) {t}.Push(arc::location(s));").unwrap();
                format!("{address}{t}")
            }
            Ty::Record(_) => format!("{address}a{i}"),
            Ty::GuidArray => {
                if p.out {
                    writeln!(after, "    a{i}.clear();\n    for (const API_Guid &g : {t}) a{i}.push_back(arc::fromApi(g));").unwrap();
                }
                writeln!(before, "    GS::Array<API_Guid> {t};\n    for (const ArcGuid &g : a{i}) {t}.Push(arc::toApi(g));").unwrap();
                format!("{address}{t}")
            }
            Ty::RecordArray(r) => {
                if p.out {
                    writeln!(
                        after,
                        "    a{i}.clear();\n    for (const ::{r} &v : {t}) a{i}.push_back(v);"
                    )
                    .unwrap();
                }
                writeln!(
                    before,
                    "    GS::Array<::{r}> {t};\n    for (const ::{r} &v : a{i}) {t}.Push(v);"
                )
                .unwrap();
                format!("{address}{t}")
            }
        };
        call.push(argument);
    }
    // Zeroed, so that the destructor, or a second call, finds nothing left to free.
    if f.name == "ACAPI_DisposeElemMemoHdls" {
        after.push_str("    if (err == NoError) std::memset(&a0, 0, sizeof a0);\n");
    }
    let call = format!("::{}({})", f.name, call.join(", "));
    let (rust_ret, cpp_ret, body) = match &f.ret {
        Ret::ErrorCode => (
            "Result<()>".to_owned(),
            "void".to_owned(),
            format!("{before}    const GSErrCode err = {call};\n{after}    arc::check(err);\n"),
        ),
        Ret::Void => (
            "Result<()>".into(),
            "void".into(),
            format!("{before}    {call};\n{after}"),
        ),
        Ret::Value(ty) => {
            let (rust, cpp, convert) = match ty {
                Ty::Scalar(s) => (s.rust(), s.cpp(), format!("static_cast<{}>(r)", s.cpp())),
                Ty::Guid => ("ArcGuid".into(), "ArcGuid".into(), "arc::fromApi(r)".into()),
                Ty::RecordArray(r) => (
                    format!("UniquePtr<CxxVector<{}>>", rust_name(r)),
                    format!("std::unique_ptr<std::vector<::{r}>>"),
                    "arc::toVector(r)".into(),
                ),
                Ty::Record(r) => (
                    format!("UniquePtr<{}>", rust_name(r)),
                    format!("std::unique_ptr<::{r}>"),
                    format!("std::make_unique<::{r}>(r)"),
                ),
                _ => ("String".into(), "rust::String".into(), "arc::str(r)".into()),
            };
            (
                format!("Result<{rust}>"),
                cpp,
                format!("{before}    const auto r = {call};\n{after}    return {convert};\n"),
            )
        }
    };
    // On the declaration itself, so that editors find it through the re-export.
    let mut doc = format!("`{}`", f.name);
    if !f.doc.is_empty() {
        doc = format!("{}\n\nC++: {doc}", doc::link(&f.doc, &e.links));
    }
    if let Some((_, note)) = NOTES.iter().find(|n| n.0 == f.name) {
        write!(doc, "\n\n{note}").unwrap();
    }
    if nested {
        doc.push_str("\n\nNested containers are concatenated: `*_sizes` gives how many values each entry has.");
    }
    e.bridge.push_str(&attribute("        ", &doc));
    e.function(
        name,
        &rust_params.join(", "),
        &rust_ret,
        &cpp_params.join(", "),
        &cpp_ret,
        &body,
    );
}

fn wrap_record(e: &mut Emitter, r: &Record, in_arrays: bool) {
    let n = &r.name;
    let rn = rust_name(n);
    let doc = with_cpp_name(&doc::link(&r.doc, &e.links), n);
    e.bridge.push_str(&attribute("        ", &doc));
    if rn != *n {
        writeln!(e.bridge, "        #[cxx_name = \"{n}\"]").unwrap();
    }
    writeln!(e.bridge, "        type {rn};").unwrap();
    let mut methods = String::new();
    let mut used: HashSet<String> = ["new", "list", "push"].map(String::from).into();

    if r.constructible {
        let new = ident(&format!("arc_new_{n}"));
        let make = if r.is_union {
            "alloc_zeroed"
        } else {
            "make_zeroed"
        };
        e.function(
            &new,
            "",
            &format!("UniquePtr<{rn}>"),
            "",
            &format!("std::unique_ptr<::{n}>"),
            &format!("    return arc::{make}<::{n}>();\n"),
        );
        writeln!(methods, "    /// A zero-initialized value, as the DevKit expects before filling in fields.\n    pub fn new() -> cxx::UniquePtr<Self> {{ ffi::{new}() }}").unwrap();
    }
    if in_arrays {
        let new = ident(&format!("arc_list_{n}"));
        e.function(
            &new,
            "",
            &format!("UniquePtr<CxxVector<{rn}>>"),
            "",
            &format!("std::unique_ptr<std::vector<::{n}>>"),
            &format!("    return std::make_unique<std::vector<::{n}>>();\n"),
        );
        let push = ident(&format!("arc_push_{n}"));
        e.function(
            &push,
            &format!("list: Pin<&mut CxxVector<{rn}>>, item: &{rn}"),
            "",
            &format!("std::vector<::{n}> &list, const ::{n} &item"),
            "void",
            "    list.push_back(item);\n",
        );
        writeln!(
            methods,
            "    pub fn list() -> cxx::UniquePtr<cxx::CxxVector<Self>> {{ ffi::{new}() }}"
        )
        .unwrap();
        writeln!(methods, "    pub fn push(&self, list: Pin<&mut cxx::CxxVector<Self>>) {{ ffi::{push}(list, self) }}").unwrap();
    }

    // Kinds of fields added later come last, so that they never take an earlier method's name.
    let (first, later): (Vec<&Field>, Vec<&Field>) = r.fields.iter().partition(|f| {
        matches!(
            f.ty,
            FieldTy::Value(_) | FieldTy::CString | FieldTy::UString
        ) && !matches!(f.ty, FieldTy::Value(Ty::Location))
    });
    for field in first.into_iter().chain(later) {
        let f = &field.name;
        let method = ident(f);
        if used.contains(&method) || used.contains(&format!("set_{method}")) {
            continue;
        }
        used.insert(method.clone());
        let get = ident(&format!("arc_get_{n}_{f}"));
        let set = ident(&format!("arc_set_{n}_{f}"));
        let cpp_self = format!("const ::{n} &v");
        let cpp_mut = format!("::{n} &v");

        // Nested structs are borrowed, not copied.
        if let FieldTy::Value(Ty::Record(sub)) = &field.ty {
            let mutable = ident(&format!("arc_mut_{n}_{f}"));
            e.function(
                &get,
                &format!("v: &{rn}"),
                &format!("&{}", rust_name(sub)),
                &cpp_self,
                &format!("const ::{sub} &"),
                &format!("    return v.{f};\n"),
            );
            e.function(
                &mutable,
                &format!("v: Pin<&mut {rn}>"),
                &format!("Pin<&mut {}>", rust_name(sub)),
                &cpp_mut,
                &format!("::{sub} &"),
                &format!("    return v.{f};\n"),
            );
            methods.push_str(&e.doc("    ", &field.doc));
            writeln!(
                methods,
                "    pub fn {method}(&self) -> &ffi::{} {{ ffi::{get}(self) }}",
                rust_name(sub)
            )
            .unwrap();
            let name = unique(format!("{}_mut", method.trim_end_matches('_')), &mut used);
            methods.push_str(&e.doc("    ", &field.doc));
            writeln!(methods, "    pub fn {name}(self: Pin<&mut Self>) -> Pin<&mut ffi::{}> {{ ffi::{mutable}(self) }}", rust_name(sub)).unwrap();
            continue;
        }

        if !matches!(
            field.ty,
            FieldTy::Value(_) | FieldTy::CString | FieldTy::UString
        ) {
            wrap_field(e, &mut methods, &mut used, n, &rn, field);
            continue;
        }

        // (returned by Rust, taken by Rust), (returned by C++, taken by C++), getter, setter
        let (rust, cpp, getter, setter) = match &field.ty {
            FieldTy::Value(Ty::Scalar(s)) => (
                (s.rust(), s.rust()),
                (s.cpp(), s.cpp()),
                format!("    return static_cast<{}>(v.{f});\n", s.cpp()),
                format!("    v.{f} = static_cast<decltype(v.{f})>(x);\n"),
            ),
            FieldTy::Value(Ty::Guid) => (
                ("ArcGuid".into(), "&ArcGuid".into()),
                ("ArcGuid".into(), "const ArcGuid &".into()),
                format!("    return arc::fromApi(v.{f});\n"),
                format!("    v.{f} = arc::toApi(x);\n"),
            ),
            FieldTy::Value(Ty::UniString) => (
                ("String".into(), "&str".into()),
                ("rust::String".into(), "rust::Str".into()),
                format!("    return arc::str(v.{f});\n"),
                format!("    v.{f} = arc::uni(x);\n"),
            ),
            FieldTy::Value(Ty::GuidArray) => (
                ("Vec<ArcGuid>".into(), "&Vec<ArcGuid>".into()),
                (
                    "rust::Vec<ArcGuid>".into(),
                    "const rust::Vec<ArcGuid> &".into(),
                ),
                format!(
                    "    rust::Vec<ArcGuid> out;\n    for (const API_Guid &g : v.{f}) out.push_back(arc::fromApi(g));\n    return out;\n"
                ),
                format!(
                    "    v.{f}.Clear();\n    for (const ArcGuid &g : x) v.{f}.Push(arc::toApi(g));\n"
                ),
            ),
            FieldTy::Value(Ty::Location) => (
                ("String".into(), "&str".into()),
                ("rust::String".into(), "rust::Str".into()),
                format!("    return arc::path(v.{f});\n"),
                format!("    v.{f} = arc::location(x);\n"),
            ),
            FieldTy::CString => (
                ("String".into(), "&str".into()),
                ("rust::String".into(), "rust::Str".into()),
                format!("    return rust::String::lossy(v.{f}, strnlen(v.{f}, sizeof v.{f}));\n"),
                format!(
                    "    std::memset(v.{f}, 0, sizeof v.{f});\n    std::memcpy(v.{f}, x.data(), x.size() < sizeof v.{f} ? x.size() : sizeof v.{f} - 1);\n"
                ),
            ),
            FieldTy::UString => (
                ("String".into(), "&str".into()),
                ("rust::String".into(), "rust::Str".into()),
                format!("    return arc::fromUChars(v.{f});\n"),
                format!("    arc::toUChars(v.{f}, x);\n"),
            ),
            FieldTy::Value(
                Ty::Record(_)
                | Ty::RecordArray(_)
                | Ty::LocationArray
                | Ty::Filled { .. }
                | Ty::CStr
                | Ty::CharBuffer(_)
                | Ty::Container(..)
                | Ty::Null
                | Ty::Allocated { .. }
                | Ty::Count
                | Ty::OptionalScalar(_),
            ) => {
                unreachable!("handled above or never parsed")
            }
            FieldTy::GsGuid
            | FieldTy::Fixed(..)
            | FieldTy::Pointer(_)
            | FieldTy::Container(_)
            | FieldTy::Optional(_)
            | FieldTy::Overridden(_) => unreachable!("handled by wrap_field"),
        };
        e.function(
            &get,
            &format!("v: &{rn}"),
            &rust.0,
            &cpp_self,
            &cpp.0,
            &getter,
        );
        e.function(
            &set,
            &format!("v: Pin<&mut {rn}>, x: {}", rust.1),
            "",
            &format!("{cpp_mut}, {} x", cpp.1),
            "void",
            &setter,
        );
        let public = |t: &str| t.replace("ArcGuid", "crate::Guid");
        methods.push_str(&e.doc("    ", &field.doc));
        writeln!(
            methods,
            "    pub fn {method}(&self) -> {} {{ ffi::{get}(self) }}",
            public(&rust.0)
        )
        .unwrap();
        methods.push_str(&e.doc("    ", &field.doc));
        writeln!(methods, "    pub fn set_{method}(self: Pin<&mut Self>, value: {}) {{ ffi::{set}(self, value) }}", public(&rust.1)).unwrap();
        used.insert(format!("set_{method}"));
    }

    if !methods.is_empty() {
        writeln!(e.methods, "impl ffi::{rn} {{\n{methods}}}\n").unwrap();
    }
}

/// The accessors of one field, both sides.
struct Accessors<'a> {
    e: &'a mut Emitter,
    methods: &'a mut String,
    record: &'a str,
    rust_record: &'a str,
    field: &'a Field,
}

impl Accessors<'_> {
    /// One C++ function taking the struct as `s`, plus `params` as (name, Rust type, C++ type).
    #[allow(clippy::too_many_arguments)]
    fn function(
        &mut self,
        verb: &str,
        mutable: bool,
        params: &[(String, String, String)],
        rust_ret: &str,
        cpp_ret: &str,
        body: &str,
    ) -> String {
        let (n, rn, f) = (self.record, self.rust_record, &self.field.name);
        let name = ident(&format!("arc_{verb}_{n}_{f}"));
        let mut rust = vec![if mutable {
            format!("s: Pin<&mut {rn}>")
        } else {
            format!("s: &{rn}")
        }];
        let mut cpp = vec![if mutable {
            format!("::{n} &s")
        } else {
            format!("const ::{n} &s")
        }];
        for (param, rust_ty, cpp_ty) in params {
            rust.push(format!("{param}: {rust_ty}"));
            cpp.push(format!("{cpp_ty} {param}"));
        }
        self.e.function(
            &name,
            &rust.join(", "),
            rust_ret,
            &cpp.join(", "),
            cpp_ret,
            body,
        );
        name
    }

    /// A public method, documented like the field.
    fn method(&mut self, signature: String, body: String) {
        let doc = self.e.doc("    ", &self.field.doc);
        self.methods.push_str(&doc);
        writeln!(self.methods, "    pub fn {signature} {{ {body} }}").unwrap();
    }
}

/// The public spelling of one value.
fn public_type(ty: &Ty) -> String {
    match ty {
        Ty::Scalar(s) => s.rust(),
        Ty::Guid => "crate::Guid".into(),
        Ty::Record(r) => format!("ffi::{}", rust_name(r)),
        _ => "String".into(),
    }
}

/// The public spelling of a vector of them.
fn public_vector(ty: &Ty) -> String {
    match ty {
        Ty::Record(_) => format!("cxx::CxxVector<{}>", public_type(ty)),
        _ => format!("Vec<{}>", public_type(ty)),
    }
}

/// C++ assigning the input columns `x0`, `x1` to the empty or cleared container `into`.
fn fill(shape: &Shape, into: &str) -> String {
    match shape {
        Shape::Array(e) => format!(
            "    for (const auto &v : x0) {into}.Push({});\n",
            read_element(e, "v")
        ),
        Shape::Set(e) => format!(
            "    for (const auto &v : x0) {into}.Add({});\n",
            read_element(e, "v")
        ),
        Shape::Table(k, v) => format!(
            "    for (std::size_t n = 0; n < x0.size(); ++n) {into}.Add({}, {});\n",
            read_element(k, "x0[n]"),
            read_element(v, "x1[n]")
        ),
        _ => unreachable!("only flat containers are inputs"),
    }
}

/// Getter and, for flat ones, setter of a container, which may be a `GS::Optional`.
fn wrap_container(a: &mut Accessors, method: &str, shape: &Shape, optional: bool) {
    let f = a.field.name.clone();
    let source = if optional {
        format!("s.{f}.Get()")
    } else {
        format!("s.{f}")
    };
    let columns = rows(shape, method);
    let flat = match shape {
        Shape::Array(e) | Shape::Set(e) => e.is_value(),
        Shape::Table(k, v) => k.is_value() && v.is_value(),
        _ => false,
    };
    // C++ appending every element of the container to the vectors named `into`.
    let copy = |into: Vec<String>| {
        let mut into = into.into_iter();
        let mut body = String::new();
        match shape {
            Shape::Array(e) | Shape::Set(e) => push_element(e, "v", &mut into, 0, &mut body),
            Shape::Table(k, v) => {
                push_element(k, "arc::deref(v.key)", &mut into, 0, &mut body);
                push_element(v, "arc::deref(v.value)", &mut into, 0, &mut body);
            }
            _ => unreachable!("not passed as vectors"),
        }
        let copy = format!("    for (const auto &v : {source}) {{\n{body}    }}\n");
        if optional {
            format!("    if (s.{f}.HasValue()) {{\n{copy}    }}\n")
        } else {
            copy
        }
    };
    let has = optional.then(|| {
        a.function(
            "has",
            false,
            &[],
            "bool",
            "bool",
            &format!("    return s.{f}.HasValue();\n"),
        )
    });

    if let [(_, ty)] = columns.as_slice() {
        let (_, column) = column_types(ty, true);
        let column = column.trim_end_matches(" &").to_owned();
        let public = public_vector(ty);
        let (get, public) = if let Ty::Record(r) = ty {
            let get = a.function(
                "get",
                false,
                &[],
                &format!("UniquePtr<CxxVector<{}>>", rust_name(r)),
                &format!("std::unique_ptr<{column}>"),
                &format!(
                    "    auto out = std::make_unique<{column}>();\n{}    return out;\n",
                    copy(vec!["(*out)".into()])
                ),
            );
            (get, format!("cxx::UniquePtr<{public}>"))
        } else {
            let rust = match ty {
                Ty::Guid => "Vec<ArcGuid>".into(),
                _ => public.clone(),
            };
            let get = a.function(
                "get",
                false,
                &[],
                &rust,
                &column,
                &format!(
                    "    {column} out;\n{}    return out;\n",
                    copy(vec!["out".into()])
                ),
            );
            (get, public)
        };
        match &has {
            Some(has) => a.method(
                format!("{method}(&self) -> Option<{public}>"),
                format!("ffi::{has}(self).then(|| ffi::{get}(self))"),
            ),
            None => a.method(
                format!("{method}(&self) -> {public}"),
                format!("ffi::{get}(self)"),
            ),
        }
    } else {
        let mut params = Vec::new();
        let mut signature = Vec::new();
        let mut names = Vec::new();
        let mut clear = String::new();
        for (j, (column, ty)) in columns.iter().enumerate() {
            let (rust, cpp) = column_types(ty, true);
            let column = ident(column);
            let public = match ty {
                Ty::Record(_) => format!("Pin<&mut {}>", public_vector(ty)),
                _ => format!("&mut {}", public_vector(ty)),
            };
            signature.push(format!("{column}: {public}"));
            params.push((format!("x{j}"), rust, cpp));
            names.push(column);
            writeln!(clear, "    x{j}.clear();").unwrap();
        }
        let into = (0..columns.len()).map(|j| format!("x{j}")).collect();
        let get = a.function(
            "get",
            false,
            &params,
            "",
            "void",
            &format!("{clear}{}", copy(into)),
        );
        let call = format!("ffi::{get}(self, {})", names.join(", "));
        let mut signature = format!("{method}(&self, {})", signature.join(", "));
        match &has {
            Some(has) => {
                signature.push_str(" -> bool");
                a.method(signature, format!("{call}; ffi::{has}(self)"));
            }
            None => a.method(signature, call),
        }
    }

    if optional {
        let clear = a.function(
            "clear",
            true,
            &[],
            "",
            "void",
            &format!("    s.{f} = GS::NoValue;\n"),
        );
        a.method(
            format!("clear_{method}(self: Pin<&mut Self>)"),
            format!("ffi::{clear}(self)"),
        );
    }
    if !flat {
        return;
    }
    let mut params = Vec::new();
    let mut signature = Vec::new();
    let mut names = Vec::new();
    for (j, (column, ty)) in columns.iter().enumerate() {
        let (rust, cpp) = column_types(ty, false);
        let column = ident(column);
        signature.push(format!("{column}: &{}", public_vector(ty)));
        params.push((format!("x{j}"), rust, cpp));
        names.push(column);
    }
    // Built aside for an optional, which has no container to fill yet.
    let mut body = if matches!(shape, Shape::Table(..)) {
        "    arc::sameSize(x0.size(), x1.size());\n".to_owned()
    } else {
        String::new()
    };
    if optional {
        write!(
            body,
            "    std::decay_t<decltype(s.{f}.Get())> out;\n{}    s.{f} = out;\n",
            fill(shape, "out")
        )
        .unwrap();
    } else {
        write!(
            body,
            "    s.{f}.Clear();\n{}",
            fill(shape, &format!("s.{f}"))
        )
        .unwrap();
    }
    // Keys and values can differ in length, which is an error.
    let (rust_ret, ret) = if columns.len() > 1 {
        ("Result<()>", " -> Result<(), cxx::Exception>")
    } else {
        ("", "")
    };
    let set = a.function("set", true, &params, rust_ret, "void", &body);
    a.method(
        format!(
            "set_{method}(self: Pin<&mut Self>, {}){ret}",
            signature.join(", ")
        ),
        format!("ffi::{set}(self, {})", names.join(", ")),
    );
}

/// A single value that may be absent: `GS::Optional` or `APIOptional`. `has`, `get`, `set` and
/// `clear` are the C++ expressions and statements.
struct Maybe {
    has: String,
    get: String,
    set: String,
    clear: String,
}

fn wrap_maybe(a: &mut Accessors, method: &str, suffix: &str, ty: &Ty, c: Maybe, by_value: bool) {
    let verb = |v: &str| format!("{v}{suffix}");
    let has = a.function(
        &verb("has"),
        false,
        &[],
        "bool",
        "bool",
        &format!("    return {};\n", c.has),
    );
    let (rust, cpp) = match ty {
        Ty::Scalar(s) => (s.rust(), s.cpp()),
        Ty::Guid => ("ArcGuid".into(), "ArcGuid".into()),
        Ty::Record(r) if by_value => (
            format!("UniquePtr<{}>", rust_name(r)),
            format!("std::unique_ptr<::{r}>"),
        ),
        Ty::Record(r) => (format!("&{}", rust_name(r)), format!("const ::{r} &")),
        _ => ("String".into(), "rust::String".into()),
    };
    let get = a.function(
        &verb("get"),
        false,
        &[],
        &rust,
        &cpp,
        &format!("    return {};\n", c.get),
    );
    let public = match ty {
        Ty::Record(_) if by_value => format!("cxx::UniquePtr<{}>", public_type(ty)),
        Ty::Record(_) => format!("&{}", public_type(ty)),
        _ => public_type(ty),
    };
    a.method(
        format!("{method}{suffix}(&self) -> Option<{public}>"),
        format!("ffi::{has}(self).then(|| ffi::{get}(self))"),
    );

    let (rust, cpp) = match ty {
        Ty::Scalar(s) => (s.rust(), s.cpp()),
        Ty::Guid => ("&ArcGuid".into(), "const ArcGuid &".into()),
        Ty::Record(r) => (format!("&{}", rust_name(r)), format!("const ::{r} &")),
        _ => ("&str".into(), "rust::Str".into()),
    };
    let set = a.function(
        &verb("set"),
        true,
        &[("x".into(), rust, cpp)],
        "",
        "void",
        &format!("    {}\n", c.set),
    );
    let clear = (!c.clear.is_empty()).then(|| {
        a.function(
            "clear",
            true,
            &[],
            "",
            "void",
            &format!("    {}\n", c.clear),
        )
    });
    let public = match ty {
        Ty::Record(_) => format!("&{}", public_type(ty)),
        Ty::Guid => "&crate::Guid".into(),
        Ty::Scalar(_) => public_type(ty),
        _ => "&str".into(),
    };
    match &clear {
        // One setter for both: `None` clears.
        Some(clear) if suffix.is_empty() && !matches!(ty, Ty::Record(_)) => a.method(
            format!("set_{method}(self: Pin<&mut Self>, value: Option<{public}>)"),
            format!(
                "match value {{ Some(value) => ffi::{set}(self, value), None => ffi::{clear}(self) }}"
            ),
        ),
        _ => {
            a.method(
                format!("set_{method}{suffix}(self: Pin<&mut Self>, value: {public})"),
                format!("ffi::{set}(self, value)"),
            );
            if let Some(clear) = &clear {
                a.method(
                    format!("clear_{method}(self: Pin<&mut Self>)"),
                    format!("ffi::{clear}(self)"),
                );
            }
        }
    }
}

/// Accessors of the kinds of field that are not a plain value.
fn wrap_field(
    e: &mut Emitter,
    methods: &mut String,
    used: &mut HashSet<String>,
    record: &str,
    rust_record: &str,
    field: &Field,
) {
    let f = &field.name;
    let method = ident(f);
    for prefix in ["set_", "clear_"] {
        used.insert(format!("{prefix}{method}"));
    }
    used.insert(method.clone());
    let a = &mut Accessors {
        e,
        methods,
        record,
        rust_record,
        field,
    };
    match &field.ty {
        FieldTy::GsGuid => {
            let get = a.function(
                "get",
                false,
                &[],
                "ArcGuid",
                "ArcGuid",
                &format!("    return arc::fromApi(GSGuid2APIGuid(s.{f}));\n"),
            );
            a.method(
                format!("{method}(&self) -> crate::Guid"),
                format!("ffi::{get}(self)"),
            );
            let set = a.function(
                "set",
                true,
                &[("x".into(), "&ArcGuid".into(), "const ArcGuid &".into())],
                "",
                "void",
                &format!("    s.{f} = APIGuid2GSGuid(arc::toApi(x));\n"),
            );
            a.method(
                format!("set_{method}(self: Pin<&mut Self>, value: &crate::Guid)"),
                format!("ffi::{set}(self, value)"),
            );
        }
        FieldTy::Pointer(ty) => {
            let location = *ty == Ty::Location;
            let read = if location { "path" } else { "str" };
            let get = a.function(
                "get",
                false,
                &[],
                "String",
                "rust::String",
                &format!("    return s.{f} == nullptr ? rust::String() : arc::{read}(*s.{f});\n"),
            );
            a.method(
                format!("{method}(&self) -> String"),
                format!("ffi::{get}(self)"),
            );
            let value = if location {
                "x.empty() ? nullptr : new IO::Location(arc::location(x))"
            } else {
                "new GS::UniString(arc::uni(x))"
            };
            let set = a.function(
                "set",
                true,
                &[("x".into(), "&str".into(), "rust::Str".into())],
                "",
                "void",
                &format!("    s.{f} = {value};\n"),
            );
            a.methods.push_str(
                "    /// Points the field at a new copy of `value`. The wrapper never frees it, since who\n    /// owns this pointer depends on the call, so avoid setting it in long loops.\n",
            );
            writeln!(a.methods, "    pub fn set_{method}(self: Pin<&mut Self>, value: &str) {{ ffi::{set}(self, value) }}").unwrap();
        }
        FieldTy::Fixed(ty @ Ty::Record(r), size) => {
            let sub = rust_name(r);
            let index = [("i".to_owned(), "usize".to_owned(), "std::size_t".to_owned())];
            let public = public_type(ty);
            let body = format!("    return s.{f}[i];\n");
            let get = a.function(
                "at",
                false,
                &index,
                &format!("&{sub}"),
                &format!("const ::{r} &"),
                &body,
            );
            a.method(
                format!("{method}(&self, index: usize) -> Option<&{public}>"),
                format!("(index < {size}).then(|| ffi::{get}(self, index))"),
            );
            let get = a.function(
                "at_mut",
                true,
                &index,
                &format!("Pin<&mut {sub}>"),
                &format!("::{r} &"),
                &body,
            );
            let name = unique(format!("{}_mut", method.trim_end_matches('_')), used);
            a.method(
                format!("{name}(self: Pin<&mut Self>, index: usize) -> Option<Pin<&mut {public}>>"),
                format!("(index < {size}).then(|| ffi::{get}(self, index))"),
            );
        }
        FieldTy::Fixed(ty, size) => {
            let (rust, cpp, element, read) = match ty {
                Ty::Scalar(s) => (
                    s.rust(),
                    s.cpp(),
                    format!("static_cast<std::decay_t<decltype(s.{f}[0])>>(x[i])"),
                    format!("static_cast<{}>(s.{f}[i])", s.cpp()),
                ),
                _ => (
                    "ArcGuid".into(),
                    "ArcGuid".into(),
                    "arc::toApi(x[i])".into(),
                    format!("arc::fromApi(s.{f}[i])"),
                ),
            };
            let public = public_type(ty);
            let get = a.function(
                "get",
                false,
                &[],
                &format!("Vec<{rust}>"),
                &format!("rust::Vec<{cpp}>"),
                &format!(
                    "    rust::Vec<{cpp}> out;\n    for (std::size_t i = 0; i < {size}; ++i) out.push_back({read});\n    return out;\n"
                ),
            );
            a.method(
                format!("{method}(&self) -> [{public}; {size}]"),
                format!("ffi::{get}(self).try_into().unwrap_or_else(|_| unreachable!())"),
            );
            let set = a.function(
                "set",
                true,
                &[(
                    "x".into(),
                    format!("&[{rust}]"),
                    format!("rust::Slice<const {cpp}>"),
                )],
                "",
                "void",
                &format!("    for (std::size_t i = 0; i < {size}; ++i) s.{f}[i] = {element};\n"),
            );
            a.method(
                format!("set_{method}(self: Pin<&mut Self>, value: &[{public}; {size}])"),
                format!("ffi::{set}(self, value)"),
            );
        }
        FieldTy::Container(shape) => wrap_container(a, &method, shape, false),
        FieldTy::Optional(shape) if !shape.is_value() => wrap_container(a, &method, shape, true),
        FieldTy::Optional(shape) => {
            let ty = match shape {
                Shape::Value(ty) => ty.clone(),
                _ => Ty::Guid,
            };
            let value = format!("s.{f}.Get()");
            let (get, set) = match (shape, &ty) {
                (Shape::GsGuid, _) => (
                    format!("arc::fromApi(GSGuid2APIGuid({value}))"),
                    "APIGuid2GSGuid(arc::toApi(x))".into(),
                ),
                (_, Ty::Scalar(s)) => (
                    format!("static_cast<{}>({value})", s.cpp()),
                    format!("static_cast<std::decay_t<decltype({value})>>(x)"),
                ),
                (_, Ty::Guid) => (format!("arc::fromApi({value})"), "arc::toApi(x)".into()),
                (_, Ty::UniString) => (format!("arc::str({value})"), "arc::uni(x)".into()),
                _ => (value, "x".into()),
            };
            let code = Maybe {
                has: format!("s.{f}.HasValue()"),
                get,
                set: format!("s.{f} = {set};"),
                clear: format!("s.{f} = GS::NoValue;"),
            };
            wrap_maybe(a, &method, "", &ty, code, false);
        }
        FieldTy::Overridden(alternatives) => {
            let variant = alternatives.len() > 1;
            for (k, ty) in alternatives.iter().enumerate() {
                let (suffix, cpp) = match ty {
                    Ty::Scalar(s) => ("_pen", s.cpp()),
                    Ty::Record(r) if r == "API_RGBColor" => ("_rgb", format!("::{r}")),
                    Ty::Record(r) => ("_index", format!("::{r}")),
                    _ => unreachable!("only numbers and structs are overridden"),
                };
                let suffix = if variant { suffix } else { "" };
                let value = format!("s.{f}.value");
                let input = match ty {
                    Ty::Scalar(_) if variant => format!("static_cast<{cpp}>(x)"),
                    Ty::Scalar(_) => format!("static_cast<std::decay_t<decltype({value})>>(x)"),
                    _ => "x".into(),
                };
                let get = match ty {
                    Ty::Scalar(_) if !variant => format!("static_cast<{cpp}>({value})"),
                    Ty::Record(_) if variant => {
                        format!("std::make_unique<{cpp}>({value}.Get<{cpp}>())")
                    }
                    _ if variant => format!("{value}.Get<{cpp}>()"),
                    _ => value.clone(),
                };
                let code = Maybe {
                    has: if variant {
                        format!("s.{f}.hasValue && {value}.IsType<{cpp}>()")
                    } else {
                        format!("s.{f}.hasValue")
                    },
                    get,
                    set: format!("{value} = {input}; s.{f}.hasValue = true;"),
                    // Once for the field, not for each alternative.
                    clear: if k == 0 {
                        format!("s.{f}.hasValue = false;")
                    } else {
                        String::new()
                    },
                };
                wrap_maybe(a, &method, suffix, ty, code, variant);
            }
        }
        FieldTy::Value(_) | FieldTy::CString | FieldTy::UString => {
            unreachable!("handled by wrap_record")
        }
    }
}

pub fn emit(model: &Model) -> Output {
    let mut e = Emitter::default();

    let in_arrays: BTreeSet<String> = model
        .functions
        .iter()
        .flat_map(|f| &f.params)
        .flat_map(|p| match &p.ty {
            Ty::RecordArray(r) => vec![r.clone()],
            Ty::Allocated { element, .. } => match &**element {
                Ty::Record(r) => vec![r.clone()],
                _ => vec![],
            },
            Ty::Container(shape, _) if !matches!(**shape, Shape::Optional(_)) => {
                rows(shape, &p.name)
                    .into_iter()
                    .filter_map(|(_, ty)| match ty {
                        Ty::Record(r) => Some(r),
                        _ => None,
                    })
                    .collect()
            }
            Ty::Filled { record, .. } => vec![record.clone()],
            _ => vec![],
        })
        .chain(
            model
                .records
                .iter()
                .flat_map(|r| &r.fields)
                .flat_map(|f| match &f.ty {
                    FieldTy::Container(shape) => rows(shape, "v"),
                    FieldTy::Optional(shape) if !shape.is_value() => rows(shape, "v"),
                    _ => vec![],
                })
                .filter_map(|(_, ty)| match ty {
                    Ty::Record(r) => Some(r),
                    _ => None,
                }),
        )
        .collect();
    // Every public path is settled first, so that documentation can link forwards too.
    let mut modules: BTreeMap<String, (HashSet<String>, String)> = BTreeMap::new();
    let mut wrappers = HashSet::new();
    let mut functions = Vec::new();
    for f in &model.functions {
        let wrapper = unique(ident(&format!("arc_{}", f.name)), &mut wrappers);
        let rest = f.name.trim_start_matches("ACAPI_");
        let (module, item) = rest.split_once('_').unwrap_or(("general", rest));
        let module = snake(module);
        let (used, body) = modules.entry(module.clone()).or_default();
        let item = unique(snake(item), used);
        // Inlined, so that each function gets its page under its public name.
        writeln!(
            body,
            "    #[doc(inline)]\n    pub use super::ffi::{wrapper} as {item};"
        )
        .unwrap();
        // The first of several overloads is the one linked to.
        e.links
            .entry(f.name.clone())
            .or_insert_with(|| format!("crate::api::{module}::{item}"));
        functions.push((f, wrapper));
    }
    for r in &model.records {
        e.links.insert(
            r.name.clone(),
            format!("crate::api::{}", rust_name(&r.name)),
        );
    }
    e.links.insert("API_Guid".into(), "crate::Guid".into());
    for en in &model.enums {
        let path = format!("crate::api::enums::{}", rust_name(&en.name));
        for (value, ..) in &en.values {
            e.links
                .insert(value.clone(), format!("{path}::{}", value_name(value)));
        }
        e.links.insert(en.name.clone(), path);
    }

    for r in &model.records {
        wrap_record(&mut e, r, in_arrays.contains(&r.name));
    }
    for (f, wrapper) in &functions {
        wrap_function(&mut e, f, wrapper);
    }

    let mut rust = String::from(
        "// Generated from the DevKit headers. Do not edit.\n#[cxx::bridge]\n#[doc(hidden)]\npub mod ffi {\n    unsafe extern \"C++\" {\n        include!(\"api_gen.h\");\n        type ArcGuid = crate::Guid;\n",
    );
    rust.push_str(&e.bridge);
    rust.push_str("    }\n}\n\nuse std::pin::Pin;\n\n");
    for r in &model.records {
        writeln!(rust, "#[doc(inline)]\npub use ffi::{};", rust_name(&r.name)).unwrap();
    }
    rust.push_str("pub use crate::Guid;\n\n");
    rust.push_str(&e.methods);
    for (module, (_, body)) in &modules {
        writeln!(rust, "pub mod {module} {{\n{body}}}\n").unwrap();
    }
    rust.push_str("/// Values of the DevKit enums.\npub mod enums {\n");
    for en in &model.enums {
        let doc = with_cpp_name(&doc::link(&en.doc, &e.links), &en.name);
        rust.push_str(&attribute("    ", &doc));
        writeln!(rust, "    pub mod {} {{", rust_name(&en.name)).unwrap();
        for (name, value, doc) in &en.values {
            let ty = if i32::try_from(*value).is_ok() {
                "i32"
            } else {
                "i64"
            };
            rust.push_str(&e.doc("        ", doc));
            writeln!(
                rust,
                "        pub const {}: {ty} = {value};",
                value_name(name)
            )
            .unwrap();
        }
        rust.push_str("    }\n");
    }
    rust.push_str("}\n");

    let header = format!("#pragma once\n{PRELUDE}\n{}", e.header);
    let cpp = format!("#include \"api_gen.h\"\n\n{}", e.cpp);
    Output { rust, header, cpp }
}

const PRELUDE: &str = r#"#include "cpp/common.h"
#include "BM.hpp"
#include "Location.hpp"
#include <new>
#include <optional>
#include <type_traits>

// Memos own handles; release them together with the Rust value.
template <> struct std::default_delete<API_ElementMemo> {
    void operator()(API_ElementMemo *memo) const {
        ACAPI_DisposeElemMemoHdls(memo);
        delete memo;
    }
};

namespace arc {
template <typename T> std::unique_ptr<T> make_zeroed() {
    void *memory = ::operator new(sizeof(T));
    std::memset(memory, 0, sizeof(T));
    return std::unique_ptr<T>(::new (memory) T());
}
template <typename T> std::unique_ptr<T> alloc_zeroed() {
    void *memory = ::operator new(sizeof(T));
    std::memset(memory, 0, sizeof(T));
    return std::unique_ptr<T>(static_cast<T *>(memory));
}
// File paths. A path that does not parse gives a location the DevKit rejects.
inline IO::Location location(rust::Str path) {
    return path.empty() ? IO::Location() : IO::Location(uni(path));
}
inline rust::String path(const IO::Location &location) {
    GS::UniString out;
    location.ToPath(&out); // Stays empty for an unset location.
    return str(out);
}
template <typename C, std::size_t N> rust::String fromUChars(const C (&chars)[N]) {
    C copy[N];
    std::memcpy(copy, chars, sizeof copy);
    copy[N - 1] = 0;
    return str(GS::UniString(copy));
}
template <typename C, std::size_t N> void toUChars(C (&chars)[N], rust::Str value) {
    GS::ucsncpy(chars, uni(value).ToUStr().Get(), N - 1);
    chars[N - 1] = 0;
}
// GS containers. `HashTable` pairs hold pointers up to Archicad 27 and references since.
template <typename T> const T &deref(T *value) { return *value; }
template <typename T> const T &deref(const T &value) { return value; }
// An element of a short array, which may hold less than its capacity.
template <typename T> T at(const GS::Array<T> &array, UIndex i) {
    return i < array.GetSize() ? array[i] : T();
}
template <typename T> std::unique_ptr<std::vector<T>> toVector(const GS::Array<T> &array) {
    auto out = std::make_unique<std::vector<T>>();
    for (const T &v : array) out->push_back(v);
    return out;
}
inline void sameSize(std::size_t keys, std::size_t values) {
    if (keys != values) throw std::invalid_argument("keys and values differ in length");
}
} // namespace arc
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_snake_cased() {
        assert_eq!(snake("GetElemList"), "get_elem_list");
        assert_eq!(snake("MenuItem"), "menu_item");
        assert_eq!(snake("IFC"), "ifc");
        assert_eq!(snake("Override"), "override_");
        assert_eq!(ident("a__b"), "a_b");
    }

    #[test]
    fn prefixes_are_dropped_where_the_rest_is_a_name() {
        assert_eq!(rust_name("API_LibraryInfo"), "LibraryInfo");
        assert_eq!(rust_name("APIErrCodes"), "ErrCodes");
        assert_eq!(rust_name("API_3DModelInfo"), "API_3DModelInfo");
        assert_eq!(rust_name("API_Box"), "API_Box");
        assert_eq!(value_name("API_WallID"), "WallID");
        assert_eq!(value_name("APIERR_BADPARS"), "APIERR_BADPARS");
    }

    #[test]
    fn chars_are_copied_through_local_strings() {
        let param = |name: &str, ty: Ty, out| Param {
            name: name.into(),
            ty,
            out,
            pointer: true,
            spelling: String::new(),
        };
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Test_Chars".into(),
                params: vec![
                    param("unId", Ty::CStr, false),
                    param("legacy", Ty::Null, false),
                    param("result", Ty::CharBuffer(128), true),
                ],
                ret: Ret::ErrorCode,
                doc: String::new(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(
            out.rust.contains(
                "fn arc_ACAPI_Test_Chars(unId: &str, result: &mut String) -> Result<()>;"
            )
        );
        assert!(
            out.cpp
                .contains("::ACAPI_Test_Chars(t0.c_str(), nullptr, t2);")
        );
        assert!(out.cpp.contains("char t2[128] = {};"));
        assert!(
            out.cpp
                .contains("a2 = rust::String::lossy(t2, strnlen(t2, sizeof t2));")
        );
    }

    #[test]
    fn allocated_arrays_are_copied_and_freed() {
        let param = |name: &str, ty, out, spelling: &str| Param {
            name: name.into(),
            ty,
            out,
            pointer: true,
            spelling: spelling.into(),
        };
        let allocated = |element, handle| Ty::Allocated {
            element: Box::new(element),
            handle,
        };
        let int = Ty::Scalar(Scalar::Int {
            bits: 32,
            signed: true,
        });
        let model = Model {
            functions: vec![
                Function {
                    name: "ACAPI_Test_Pointer".into(),
                    params: vec![param(
                        "ids",
                        allocated(Ty::Record("API_Id".into()), false),
                        true,
                        "API_Id",
                    )],
                    ret: Ret::ErrorCode,
                    doc: String::new(),
                },
                Function {
                    name: "ACAPI_Test_Handle".into(),
                    params: vec![
                        param("values", allocated(int, true), true, "int"),
                        param("nValues", Ty::Count, false, "int"),
                    ],
                    ret: Ret::ErrorCode,
                    doc: String::new(),
                },
            ],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(
            out.rust
                .contains("fn arc_ACAPI_Test_Pointer(ids: Pin<&mut CxxVector<Id>>) -> Result<()>;")
        );
        assert!(out.cpp.contains("API_Id *t0 = nullptr;"));
        assert!(out.cpp.contains("::ACAPI_Test_Pointer(&t0);"));
        assert!(out.cpp.contains("a0.push_back(t0[k]);"));
        assert!(
            out.cpp
                .contains("BMKillPtr(reinterpret_cast<GSPtr *>(&t0));")
        );
        assert!(
            out.rust
                .contains("fn arc_ACAPI_Test_Handle(values: &mut Vec<i32>) -> Result<()>;")
        );
        assert!(out.cpp.contains("::ACAPI_Test_Handle(&t0, &t1);"));
        assert!(out.cpp.contains("if (static_cast<std::size_t>(t1) < n)"));
        assert!(out.cpp.contains("a0.push_back((*t0)[k]);"));
        assert!(
            out.cpp
                .contains("BMKillHandle(reinterpret_cast<GSHandle *>(&t0));")
        );
    }

    #[test]
    fn file_paths_cross_as_strings() {
        let param = |name: &str, ty, out| Param {
            name: name.into(),
            ty,
            out,
            pointer: true,
            spelling: String::new(),
        };
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Dialog_Open".into(),
                params: vec![
                    param("files", Ty::LocationArray, false),
                    param("location", Ty::Location, true),
                ],
                ret: Ret::ErrorCode,
                doc: String::new(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(out.rust.contains(
            "fn arc_ACAPI_Dialog_Open(files: &Vec<String>, location: &mut String) -> Result<()>;"
        ));
        assert!(out.cpp.contains("t0.Push(arc::location(s));"));
        assert!(out.cpp.contains("IO::Location t1 = arc::location(a1);"));
        assert!(out.cpp.contains("a1 = arc::path(t1);"));
    }

    #[test]
    fn containers_cross_as_parallel_vectors() {
        let param = |name: &str, shape, out| Param {
            name: name.into(),
            ty: Ty::Container(Box::new(shape), "GS::T".into()),
            out,
            pointer: true,
            spelling: String::new(),
        };
        let guid = || Box::new(Shape::Value(Ty::Guid));
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Test_Containers".into(),
                params: vec![
                    param(
                        "colors",
                        Shape::Table(guid(), Box::new(Shape::GsGuid)),
                        false,
                    ),
                    param(
                        "tree",
                        Shape::Table(guid(), Box::new(Shape::Array(guid()))),
                        true,
                    ),
                ],
                ret: Ret::ErrorCode,
                doc: String::new(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(out.rust.contains(
            "fn arc_ACAPI_Test_Containers(colors_keys: &Vec<ArcGuid>, colors_values: &Vec<ArcGuid>, tree_keys: &mut Vec<ArcGuid>, tree_values_sizes: &mut Vec<u32>, tree_values: &mut Vec<ArcGuid>) -> Result<()>;"
        ));
        assert!(
            out.cpp
                .contains("t0.Add(arc::toApi(a0_0[n]), APIGuid2GSGuid(arc::toApi(a0_1[n])));")
        );
        assert!(
            out.cpp
                .contains("a1_1.push_back(arc::deref(v.value).GetSize());")
        );
        assert!(out.cpp.contains("a1_2.push_back(arc::fromApi(v1));"));
    }

    #[test]
    fn single_values_are_passed_by_address() {
        let param = |name: &str, ty, out, spelling: &str| Param {
            name: name.into(),
            ty,
            out,
            pointer: true,
            spelling: spelling.into(),
        };
        let int = Scalar::Int {
            bits: 32,
            signed: true,
        };
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Test_Single".into(),
                params: vec![
                    param("type", Ty::OptionalScalar(int.clone()), false, "API_Type"),
                    param("flags", Ty::Scalar(int), false, "int"),
                ],
                ret: Ret::Value(Ty::Record("API_Index".into())),
                doc: String::new(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(out.rust.contains(
            "fn arc_ACAPI_Test_Single(has_type: bool, type_: i32, flags: i32) -> Result<UniquePtr<Index>>;"
        ));
        assert!(
            out.cpp
                .contains("const API_Type t0 = static_cast<API_Type>(a0_1);")
        );
        assert!(out.cpp.contains("int t1 = static_cast<int>(a1);"));
        assert!(
            out.cpp
                .contains("::ACAPI_Test_Single(a0_0 ? &t0 : nullptr, &t1);")
        );
        assert!(out.cpp.contains("return std::make_unique<::API_Index>(r);"));
    }

    #[test]
    fn an_empty_optional_string_is_left_out() {
        let text = |name: &str| Param {
            name: name.into(),
            ty: Ty::UniString,
            out: true,
            pointer: true,
            spelling: String::new(),
        };
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Dialog_SaveLibPartFileDialog".into(),
                params: vec![text("dialogTitle"), text("other")],
                ret: Ret::ErrorCode,
                doc: String::new(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(
            out.cpp
                .contains("::ACAPI_Dialog_SaveLibPartFileDialog(a0.empty() ? nullptr : &t0, &t1);")
        );
        assert!(out.rust.contains("leaves the default."));
    }

    #[test]
    fn a_function_becomes_a_checked_wrapper() {
        let model = Model {
            functions: vec![Function {
                name: "ACAPI_Element_Delete".into(),
                params: vec![Param {
                    name: "guids".into(),
                    ty: Ty::GuidArray,
                    out: false,
                    pointer: false,
                    spelling: String::new(),
                }],
                ret: Ret::ErrorCode,
                doc: "Deletes.".into(),
            }],
            ..Model::default()
        };
        let out = emit(&model);
        assert!(
            out.rust
                .contains("fn arc_ACAPI_Element_Delete(guids: &Vec<ArcGuid>) -> Result<()>;")
        );
        assert!(
            out.rust
                .contains("pub use super::ffi::arc_ACAPI_Element_Delete as delete;")
        );
        assert!(out.cpp.contains("arc::check(err);"));
        assert!(
            out.rust
                .contains(r#"#[doc = "Deletes.\n\nC++: `ACAPI_Element_Delete`"]"#)
        );
    }
}
