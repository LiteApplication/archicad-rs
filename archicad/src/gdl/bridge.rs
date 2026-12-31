#[cxx::bridge]
pub(super) mod ffi {
    /// Flat form of `gdl::Parameter`. `kind` is an `API_AddParID`; an array holds its items row
    /// by row in `numbers` or, for text, in `texts`.
    struct ArcGdlParameter {
        name: String,
        label: String,
        kind: i32,
        hidden: bool,
        array: bool,
        rows: i32,
        columns: i32,
        numbers: Vec<f64>,
        texts: Vec<String>,
    }

    /// A new value, already checked against the parameter. Arrays keep their number of columns.
    struct ArcGdlChange {
        name: String,
        array: bool,
        rows: i32,
        numbers: Vec<f64>,
        texts: Vec<String>,
    }

    unsafe extern "C++" {
        include!("cpp/gdl.h");

        type ArcGuid = crate::Guid;

        fn arc_gdl_parameters(guid: &ArcGuid) -> Result<Vec<ArcGdlParameter>>;
        fn arc_gdl_set(guid: &ArcGuid, changes: &[ArcGdlChange]) -> Result<()>;
    }
}
