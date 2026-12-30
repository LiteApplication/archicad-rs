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
        Ty::UniString if out => ("&mut String".into(), "rust::String &".into()),
        Ty::UniString => ("&str".into(), "rust::Str".into()),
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
    };
    (rust, cpp)
}

fn wrap_function(e: &mut Emitter, f: &Function, name: &str) {
    let mut rust_params = Vec::new();
    let mut cpp_params = Vec::new();
    let mut before = String::new();
    let mut after = String::new();
    let mut call = Vec::new();
    let mut used = HashSet::new();
    for (i, p) in f.params.iter().enumerate() {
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
                local(format!(
                    "{constness}{0} {t} = static_cast<{0}>(a{i});",
                    p.spelling
                ))
            }
            Ty::Scalar(Scalar::Enum(en)) => format!("static_cast<{en}>(a{i})"),
            Ty::Scalar(_) => format!("a{i}"),
            Ty::Guid => {
                if p.out {
                    writeln!(after, "    a{i} = arc::fromApi({t});").unwrap();
                }
                local(format!("{constness}API_Guid {t} = arc::toApi(a{i});"))
            }
            Ty::UniString => {
                if p.out {
                    writeln!(after, "    a{i} = arc::str({t});").unwrap();
                }
                local(format!("{constness}GS::UniString {t} = arc::uni(a{i});"))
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

    for field in &r.fields {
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
            FieldTy::Value(Ty::Record(_) | Ty::RecordArray(_)) => {
                unreachable!("handled above or never parsed")
            }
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

pub fn emit(model: &Model) -> Output {
    let mut e = Emitter::default();

    let in_arrays: BTreeSet<&str> = model
        .functions
        .iter()
        .flat_map(|f| &f.params)
        .filter_map(|p| match &p.ty {
            Ty::RecordArray(r) => Some(r.as_str()),
            _ => None,
        })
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
        wrap_record(&mut e, r, in_arrays.contains(r.name.as_str()));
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
#include <new>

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
