#[cxx::bridge]
pub(super) mod ffi {
    /// The type of one value.
    enum PropertyKind {
        Other,
        Boolean,
        Integer,
        Number,
        Text,
    }

    /// One value; only the field named by `kind` means something.
    struct PropertyValueRaw {
        kind: PropertyKind,
        boolean: bool,
        integer: i32,
        number: f64,
        text: String,
    }

    /// A property's value on an element. No values: there is none to read.
    struct PropertyReadingRaw {
        list: bool,
        values: Vec<PropertyValueRaw>,
    }

    struct PropertyDefinitionRaw {
        id: ArcGuid,
        group: String,
        name: String,
        kind: PropertyKind,
        list: bool,
        choice: bool,
        choices: Vec<String>,
        editable: bool,
        built_in: bool,
    }

    unsafe extern "C++" {
        include!("cpp/properties.h");

        type ArcGuid = crate::Guid;

        fn arc_property_definitions(element: &ArcGuid) -> Result<Vec<PropertyDefinitionRaw>>;
        fn arc_property_get(element: &ArcGuid, property: &ArcGuid) -> Result<PropertyReadingRaw>;
        fn arc_property_display(element: &ArcGuid, property: &ArcGuid) -> Result<String>;
        fn arc_property_set(
            element: &ArcGuid,
            property: &ArcGuid,
            list: bool,
            values: &[PropertyValueRaw],
        ) -> Result<()>;
    }
}
