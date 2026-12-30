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
    /// An `IO::Location`, passed as its path.
    Location,
    /// An `API_*` struct or union, opaque on the Rust side.
    Record(String),
    GuidArray,
    LocationArray,
    RecordArray(String),
    /// A `const char *` input string.
    CStr,
    /// Any other GS container, or `std::optional`, with its C++ spelling.
    Container(Box<Shape>, String),
    /// A `char *` the callee fills, with the size of the buffer to pass.
    CharBuffer(usize),
    /// A legacy `char *` left null in favor of its Unicode sibling; not part of the wrapper.
    Null,
    /// An array of structs or numbers the DevKit allocates and the wrapper frees: `T **`, or
    /// `T ***` for a handle.
    Allocated {
        element: Box<Ty>,
        handle: bool,
    },
    /// The length of the [`Ty::Allocated`] array; not part of the wrapper.
    Count,
    /// An input passed by address that may be left out (a null pointer).
    OptionalScalar(Scalar),
    /// An array of structs of fixed size that the callee fills, with the size and the name of
    /// the parameter telling how many it filled.
    Filled {
        record: String,
        size: usize,
        count: String,
    },
}

/// The contents of a container, which crosses as parallel vectors.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A scalar, a GUID, a string or a record.
    Value(Ty),
    /// A `GS::Guid`, which Rust sees as any other GUID.
    GsGuid,
    Pair(Box<Shape>, Box<Shape>),
    Array(Box<Shape>),
    /// `GS::HashSet`, which crosses like an array.
    Set(Box<Shape>),
    /// `GS::ArrayFB`, with its capacity.
    Fixed(Box<Shape>, usize),
    Table(Box<Shape>, Box<Shape>),
    Optional(Box<Shape>),
}

impl Shape {
    pub fn is_value(&self) -> bool {
        matches!(self, Shape::Value(_) | Shape::GsGuid)
    }

    /// Whether the struct `name` is held anywhere inside.
    pub fn holds(&self, name: &str) -> bool {
        match self {
            Shape::Value(ty) => matches!(ty, Ty::Record(r) if r == name),
            Shape::GsGuid => false,
            Shape::Array(e) | Shape::Set(e) | Shape::Fixed(e, _) | Shape::Optional(e) => {
                e.holds(name)
            }
            Shape::Pair(a, b) | Shape::Table(a, b) => a.holds(name) || b.holds(name),
        }
    }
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
    /// A `GS::Guid`.
    GsGuid,
    /// A `T[N]` of numbers, GUIDs or structs, and `N`.
    Fixed(Ty, usize),
    /// An `IO::Location *` or `GS::UniString *` to a single value.
    Pointer(Ty),
    /// A GS container held by value.
    Container(Shape),
    /// `GS::Optional`.
    Optional(Shape),
    /// `APIOptional`, with the alternatives of its `APIVariant` or else its single type.
    Overridden(Vec<Ty>),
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
