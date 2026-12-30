//! What the parser extracts from the headers, independent of libclang.

#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    Bool,
    Int {
        bits: u8,
        signed: bool,
    },
    Float,
    Double,
    /// An enum, passed as `i32`. Holds its C++ name.
    Enum(String),
}

impl Scalar {
    pub fn rust(&self) -> String {
        match self {
            Scalar::Bool => "bool".into(),
            Scalar::Int { bits, signed } => format!("{}{bits}", if *signed { 'i' } else { 'u' }),
            Scalar::Float => "f32".into(),
            Scalar::Double => "f64".into(),
            Scalar::Enum(_) => "i32".into(),
        }
    }

    /// The C++ type cxx expects for the Rust type above.
    pub fn cpp(&self) -> String {
        match self {
            Scalar::Bool => "bool".into(),
            Scalar::Int { bits, signed } => {
                format!("std::{}int{bits}_t", if *signed { "" } else { "u" })
            }
            Scalar::Float => "float".into(),
            Scalar::Double => "double".into(),
            Scalar::Enum(_) => "std::int32_t".into(),
        }
    }
}

/// A type that can cross the boundary safely.
#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Scalar(Scalar),
    Guid,
    UniString,
    /// An `API_*` struct or union, opaque on the Rust side.
    Record(String),
    GuidArray,
    RecordArray(String),
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
    /// Written by the callee (non-const pointer or reference).
    pub out: bool,
    /// Passed by address.
    pub pointer: bool,
    /// C++ spelling of a scalar passed by address, used to convert to and from it.
    pub spelling: String,
}

#[derive(Debug, Clone)]
pub enum Ret {
    Void,
    ErrorCode,
    Value(Ty),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: Ret,
    /// Markdown, empty if the header has no comment.
    pub doc: String,
}

#[derive(Debug, Clone)]
pub enum FieldTy {
    Value(Ty),
    /// `char[N]`
    CString,
    /// `GS::uchar_t[N]`
    UString,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: FieldTy,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub name: String,
    pub is_union: bool,
    pub constructible: bool,
    pub fields: Vec<Field>,
    pub doc: String,
}

#[derive(Debug, Clone)]
pub struct Enum {
    pub name: String,
    /// (name, value, documentation)
    pub values: Vec<(String, i64, String)>,
    pub doc: String,
}

#[derive(Debug, Default)]
pub struct Model {
    pub functions: Vec<Function>,
    pub records: Vec<Record>,
    pub enums: Vec<Enum>,
    /// (declaration, reason it has no wrapper)
    pub skipped: Vec<(String, String)>,
}
