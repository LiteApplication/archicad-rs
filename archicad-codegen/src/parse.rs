//! Reads the DevKit headers with libclang.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use clang::{Accessibility, Clang, Entity, EntityKind, EntityVisitResult, Index, Type, TypeKind};

use crate::doc;
use crate::model::*;

/// Functions that release memory the wrappers own, so calling them by hand is never needed.
const DENIED: &[&str] = &[];

/// What a `char *` parameter stands for, which its type does not say.
#[derive(Clone, Copy)]
enum Chars {
    /// An input string. The ones listed are ASCII: library part unique IDs, GUIDs and
    /// file extensions.
    In,
    /// An output buffer of this many bytes.
    Out(usize),
    /// Superseded by a `GS::UniString *` parameter of the same function.
    Unused,
}

/// Library part unique IDs fit `API_LibPart::ownUnID`, which is what the DevKit examples use.
const UN_ID: Chars = Chars::Out(128);

/// The `char *` parameters whose meaning is known: (function, parameter, meaning).
/// Any other keeps its function skipped.
const CHARS: &[(&str, &str, Chars)] = &[
    (
        "ACAPI_AddOnIntegration_RegisterFileType",
        "extname",
        Chars::In,
    ),
    ("ACAPI_Element_GetElemCreatorToolUnId", "unIDStr", UN_ID),
    (
        "ACAPI_Element_SetEmptyHoleUnId",
        "emptyHoleUnIdStr",
        Chars::In,
    ),
    (
        "ACAPI_Element_SetEmptyHoleUnId",
        "emptyOpeningSubtypeUnIDStr",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CheckLibPartSubtypeOf",
        "successorUnIDStr",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CheckLibPartSubtypeOf",
        "predecessorUnIDStr",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CheckLibPartSubtypeOfbyMain",
        "successorUnIDStr",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CheckLibPartSubtypeOfbyMain",
        "predecessorUnIDStr",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CompareLibPartUnIds",
        "unIDStr1",
        Chars::In,
    ),
    (
        "ACAPI_LibraryPart_CompareLibPartUnIds",
        "unIDStr2",
        Chars::In,
    ),
    ("ACAPI_LibraryPart_GetBuiltInLibpartUnId", "lpfUnId", UN_ID),
    ("ACAPI_LibraryPart_GetElemLibPartUnId", "lpfUnId", UN_ID),
    ("ACAPI_LibraryPart_GetLibPartUnIDStr", "libPartUnId", UN_ID),
    ("ACAPI_MenuItem_AddMenuItemText", "weText", Chars::Unused),
    ("ACAPI_MenuItem_GetMenuItemText", "itemText", Chars::Unused),
    ("ACAPI_MenuItem_SetMenuItemText", "itemText", Chars::Unused),
    ("ACAPI_View_GoToView", "viewGuidStr", Chars::In),
    (
        "ACAPI_Window_AddTextWindowContent",
        "content",
        Chars::Unused,
    ),
];

/// What a pointer to a single value stands for, which its type does not say.
#[derive(Clone, Copy)]
enum Single {
    /// An input, even where the pointer is not `const`.
    In,
    /// An output.
    Out,
    /// An input that a null pointer leaves out.
    Optional,
    /// Left null in favor of the function dedicated to it.
    Unused,
}

/// The pointers documented to mean one value: (function, parameter, meaning). Without an
/// entry, a pointer to a number is only taken as one if its name looks singular and it is
/// written by the callee.
const SINGLE: &[(&str, &str, Single)] = &[
    (
        "ACAPI_AddOnObject_ExistsObject",
        "objectExists",
        Single::Out,
    ),
    ("ACAPI_Drawing_CheckDrawingStatus", "guid", Single::In),
    ("ACAPI_Drawing_CheckDrawingStatus", "status", Single::Out),
    (
        "ACAPI_Element_CalcCoreOffsetToSideOffset",
        "coreOffset",
        Single::In,
    ),
    (
        "ACAPI_Element_CalcSideOffsetToCoreOffset",
        "sideOffset",
        Single::In,
    ),
    ("ACAPI_Element_ElemHasVisibleSkin", "structure", Single::In),
    ("ACAPI_Element_SolidLink_GetFlags", "linkFlags", Single::Out),
    ("ACAPI_ElementLink_GetLinkFlags", "linkFlags", Single::Out),
    (
        "ACAPI_GraphicalOverride_EnableRenovationOverride",
        "newOverrideVal",
        Single::In,
    ),
    (
        "ACAPI_GraphicalOverride_EnableVisualOverride",
        "newOverrideVal",
        Single::In,
    ),
    (
        "ACAPI_HierarchicalEditing_GetHierarchicalElementOwner",
        "hierarchicalOwnerType",
        Single::In,
    ),
    ("ACAPI_Hotlink_GetHotlinkNodes", "type", Single::Optional),
    (
        "ACAPI_Hotlink_GetHotlinkNodes",
        "enableUnplaced",
        Single::In,
    ),
    ("ACAPI_Hotlink_GetHotlinkRootNodeGuid", "type", Single::In),
    (
        "ACAPI_LibraryManagement_CopyFilesIntoLibrary",
        "overwriteIfExists",
        Single::In,
    ),
    (
        "ACAPI_LibraryManagement_GetLibPartOrigLocation",
        "libItemIndex",
        Single::In,
    ),
    ("ACAPI_MenuItem_GetMenuItemFlags", "itemFlags", Single::Out),
    ("ACAPI_MenuItem_SetMenuItemFlags", "itemFlags", Single::In),
    // An empty string would overwrite the text; `set_menu_item_text` does that job.
    (
        "ACAPI_MenuItem_SetMenuItemFlags",
        "menuItemText",
        Single::Unused,
    ),
    (
        "ACAPI_Navigator_DeleteNavigatorView",
        "silentMode",
        Single::In,
    ),
];

/// Structs a `std::vector` can be filled with: they own no memory, so copies are safe.
const VECTOR_RECORDS: &[&str] = &["API_PropertyObjectRefType"];

/// The `T **` and `T ***` parameters the DevKit allocates, and whose length and disposal are
/// known: (function, parameter, parameter holding the length). Without one, the length is
/// that of the allocated block. Any other keeps its function skipped.
const ARRAYS: &[(&str, &str, Option<&str>)] = &[
    ("ACAPI_Database_GetDetailDatabases", "databaseUnIds", None),
    ("ACAPI_Database_GetLayoutDatabases", "databaseUnIds", None),
    (
        "ACAPI_Database_GetMasterLayoutDatabases",
        "databaseUnIds",
        None,
    ),
    ("ACAPI_Database_GetSectionDatabases", "databaseUnIds", None),
    (
        "ACAPI_Database_GetElevationDatabases",
        "databaseUnIds",
        None,
    ),
    (
        "ACAPI_Database_GetInteriorElevationDatabases",
        "databaseUnIds",
        None,
    ),
    (
        "ACAPI_Database_GetWorksheetDatabases",
        "databaseUnIds",
        None,
    ),
    (
        "ACAPI_Database_GetDocumentFrom3DDatabases",
        "databaseUnIds",
        None,
    ),
    ("ACAPI_Element_GetDescriptors", "descRef", Some("nDesc")),
    (
        "ACAPI_LibraryPart_GetSectionList",
        "sections",
        Some("nSection"),
    ),
    (
        "ACAPI_LibraryPart_GetHotspots",
        "hotspots",
        Some("nHotspots"),
    ),
    ("ACAPI_ModelAccess_DecomposePgon", "cpoly", None),
    ("ACAPI_Polygon_TriangulatePoly", "coords", None),
];

/// Fixed-size output arrays: (function, parameter, parameter holding the number filled).
const FILLED: &[(&str, &str, &str)] = &[
    ("ACAPI_LibPart_PatternSearch", "result", "numFound"),
    ("ACAPI_LibraryPart_PatternSearch", "result", "numFound"),
];

/// Structs that every member of a union starts with, so reading them there is always sound.
const COMMON_HEADS: &[&str] = &["API_Attr_Head"];

struct Parser<'tu> {
    /// Definitions of `API_*` records, by name.
    definitions: HashMap<String, Entity<'tu>>,
    wanted: BTreeSet<String>,
    /// Records that are, or lie inside, a member of a union. Their bytes may belong to another
    /// member, so nothing in them may be followed as a pointer.
    in_union: BTreeSet<String>,
}

pub fn parse(header: &Path, inc: &Path, args: &[String], deny: &[String]) -> Result<Model, String> {
    let clang = Clang::new()?;
    let index = Index::new(&clang, false, false);
    let unit = index
        .parser(header)
        .arguments(args)
        .skip_function_bodies(true)
        .parse()
        .map_err(|e| format!("libclang: {e}"))?;
    let errors: Vec<String> = unit
        .get_diagnostics()
        .iter()
        .filter(|d| d.get_severity() >= clang::diagnostic::Severity::Error)
        .take(10)
        .map(|d| d.to_string())
        .collect();
    if !errors.is_empty() {
        return Err(format!("the headers do not parse:\n{}", errors.join("\n")));
    }

    let mut parser = Parser {
        definitions: HashMap::new(),
        wanted: BTreeSet::new(),
        in_union: BTreeSet::new(),
    };
    let mut functions = Vec::new();
    let mut enums = BTreeMap::new();
    unit.get_entity().visit_children(|entity, _| {
        let name = entity.get_name().unwrap_or_default();
        match entity.get_kind() {
            EntityKind::StructDecl | EntityKind::ClassDecl | EntityKind::UnionDecl
                if name.starts_with("API_") && entity.is_definition() =>
            {
                parser.definitions.insert(name, entity);
            }
            EntityKind::EnumDecl
                if name.starts_with("API") && entity.is_definition() && in_dir(&entity, inc) =>
            {
                let values = entity
                    .get_children()
                    .iter()
                    .filter_map(|c| {
                        Some((
                            c.get_name()?,
                            c.get_enum_constant_value()?.0,
                            documentation(c),
                        ))
                    })
                    .collect();
                let doc = documentation(&entity);
                enums.insert(name.clone(), Enum { name, values, doc });
            }
            EntityKind::FunctionDecl if name.starts_with("ACAPI_") && in_dir(&entity, inc) => {
                functions.push(entity);
            }
            EntityKind::LinkageSpec => return EntityVisitResult::Recurse,
            _ => {}
        }
        EntityVisitResult::Continue
    });

    parser.in_union = union_members(&parser.definitions);

    let mut model = Model::default();
    let mut seen = BTreeSet::new();
    for function in functions {
        let name = function.get_name().unwrap_or_default();
        // Redeclarations share a canonical entity; overloads do not.
        if !seen.insert((
            name.clone(),
            function.get_type().map(|t| t.get_display_name()),
        )) {
            continue;
        }
        if DENIED.contains(&name.as_str()) || deny.contains(&name) {
            model.skipped.push((name, "on the deny list".into()));
            continue;
        }
        match parser.function(&function, &name) {
            Ok(f) => model.functions.push(f),
            Err(reason) => model.skipped.push((name, reason)),
        }
    }

    // Records reachable from the wrapped functions, following their fields.
    let mut done = BTreeSet::new();
    while let Some(name) = parser.wanted.iter().find(|n| !done.contains(*n)).cloned() {
        done.insert(name.clone());
        let entity = parser.definitions[&name];
        model.records.push(parser.record(&entity, &name));
    }
    model.records.sort_by(|a, b| a.name.cmp(&b.name));
    model.enums = enums.into_values().collect();
    Ok(model)
}

fn union_members(definitions: &HashMap<String, Entity>) -> BTreeSet<String> {
    // The record a field holds by value, looking through fixed arrays.
    let held = |field: &Entity| -> Option<String> {
        let mut ty = field.get_type()?.get_canonical_type();
        while ty.get_kind() == TypeKind::ConstantArray {
            ty = ty.get_element_type()?.get_canonical_type();
        }
        (ty.get_kind() == TypeKind::Record)
            .then(|| ty.get_declaration().map(|d| qualified(&d)))
            .flatten()
    };
    let fields = |entity: &Entity| -> Vec<String> {
        entity
            .get_children()
            .iter()
            .filter(|c| c.get_kind() == EntityKind::FieldDecl)
            .filter_map(held)
            .collect()
    };
    let mut pending = Vec::new();
    for entity in definitions.values() {
        if entity.get_kind() == EntityKind::UnionDecl {
            pending.extend(fields(entity));
        }
        for child in entity.get_children() {
            if child.get_kind() == EntityKind::UnionDecl {
                pending.extend(fields(&child));
            }
        }
    }
    let mut found = BTreeSet::new();
    while let Some(name) = pending.pop() {
        let Some(entity) = definitions.get(&name) else {
            continue;
        };
        if !COMMON_HEADS.contains(&name.as_str()) && found.insert(name) {
            pending.extend(fields(entity));
        }
    }
    found
}

fn documentation(entity: &Entity) -> String {
    entity
        .get_comment()
        .map(|c| doc::markdown(&c))
        .unwrap_or_default()
}

fn in_dir(entity: &Entity, dir: &Path) -> bool {
    entity
        .get_location()
        .and_then(|l| l.get_file_location().file)
        .is_some_and(|f| f.get_path().starts_with(dir))
}

/// Whether a parameter is declared with `= value`. Child expressions are not enough: array
/// bounds and template arguments are expressions too.
fn has_default_value(parameter: &Entity) -> bool {
    parameter
        .get_range()
        .is_some_and(|r| r.tokenize().iter().any(|t| t.get_spelling() == "="))
}

fn qualified(entity: &Entity) -> String {
    let mut name = entity.get_name().unwrap_or_default();
    let mut parent = entity.get_semantic_parent();
    while let Some(p) = parent {
        // The outermost parent is the file itself. Its cursor kind changed across libclang
        // versions, so recognize it by having no parent.
        if p.get_semantic_parent().is_none() {
            break;
        }
        if let Some(n) = p.get_name() {
            name = format!("{n}::{name}");
        }
        parent = p.get_semantic_parent();
    }
    name
}

impl<'tu> Parser<'tu> {
    fn function(&mut self, entity: &Entity<'tu>, name: &str) -> Result<Function, String> {
        if entity.get_template().is_some() || entity.is_variadic() {
            return Err("variadic or template".into());
        }
        let result = entity.get_result_type().ok_or("no return type")?;
        let ret = if result.get_display_name().ends_with("GSErrCode") {
            Ret::ErrorCode
        } else if result.get_canonical_type().get_kind() == TypeKind::Void {
            Ret::Void
        } else {
            match self.value(result) {
                Some(ty @ (Ty::Scalar(_) | Ty::Guid | Ty::UniString | Ty::RecordArray(_))) => {
                    Ret::Value(ty)
                }
                // A class since Archicad 27, with nothing to release.
                Some(Ty::Record(r)) if r == "API_AttributeIndex" => Ret::Value(Ty::Record(r)),
                _ => return Err(format!("returns {}", result.get_display_name())),
            }
        };
        let arguments = entity.get_arguments().unwrap_or_default();
        let mut params = Vec::new();
        for (i, arg) in arguments.iter().enumerate() {
            // An allocated array may be followed by an optional `GS::Array` doing the same.
            let allocated = |p: &Param| matches!(p.ty, Ty::Allocated { .. });
            if has_default_value(arg) && params.iter().any(allocated) {
                break;
            }
            let ty = arg.get_type().ok_or("untyped parameter")?;
            let mut param_name = arg.get_name().unwrap_or_default();
            if param_name.is_empty() {
                param_name = format!("arg{i}");
            }
            match self
                .chars(ty, name, &param_name)
                .or_else(|| self.single(ty, name, &param_name))
                .or_else(|| self.array(ty, name, &param_name))
                .or_else(|| self.filled(ty, name, &param_name))
                .or_else(|| self.param(ty, &param_name))
            {
                // Sets were not wrapped at first: a defaulted one stays left out, so that
                // signatures do not change.
                Some(p)
                    if has_default_value(arg)
                        && matches!(&p.ty, Ty::Container(s, _) if matches!(**s, Shape::Set(_))) =>
                {
                    break;
                }
                Some(p) => params.push(p),
                // A trailing parameter with a default can simply be left out.
                None if has_default_value(arg) => break,
                None => return Err(format!("parameter {param_name}: {}", ty.get_display_name())),
            }
        }
        // Only read, though declared `GS::UniString *`.
        if matches!(
            name,
            "ACAPI_MenuItem_SetMenuItemText" | "ACAPI_MenuItem_AddMenuItemText"
        ) {
            for p in params.iter_mut().filter(|p| p.ty == Ty::UniString) {
                p.out = false;
            }
        }
        Ok(Function {
            name: name.to_owned(),
            params,
            ret,
            doc: documentation(entity),
        })
    }

    /// An allocated array listed in [`ARRAYS`], or the parameter holding its length.
    fn array(&mut self, ty: Type<'tu>, function: &str, name: &str) -> Option<Param> {
        let pointee = ty.get_canonical_type().get_pointee_type()?;
        let &(_, array, count) = ARRAYS.iter().find(|a| a.0 == function)?;
        let (ty, out, element) = if count == Some(name) {
            (Ty::Count, false, pointee)
        } else if array == name {
            let mut element = pointee.get_canonical_type().get_pointee_type()?;
            let handle = element.get_canonical_type().get_kind() == TypeKind::Pointer;
            if handle {
                element = element.get_canonical_type().get_pointee_type()?;
            }
            let value = self.value(element)?;
            if !matches!(value, Ty::Record(_) | Ty::Scalar(_)) {
                return None;
            }
            let element_ty = Box::new(value);
            (
                Ty::Allocated {
                    element: element_ty,
                    handle,
                },
                true,
                element,
            )
        } else {
            return None;
        };
        Some(Param {
            name: name.to_owned(),
            ty,
            out,
            pointer: true,
            spelling: element.get_canonical_type().get_display_name(),
        })
    }

    /// A fixed-size array listed in [`FILLED`].
    fn filled(&mut self, ty: Type<'tu>, function: &str, name: &str) -> Option<Param> {
        let &(.., count) = FILLED.iter().find(|f| f.0 == function && f.1 == name)?;
        let canonical = ty.get_canonical_type();
        if canonical.get_kind() != TypeKind::ConstantArray {
            return None;
        }
        let size = canonical.get_size()?;
        let Ty::Record(record) = self.value(canonical.get_element_type()?)? else {
            return None;
        };
        Some(Param {
            name: name.to_owned(),
            ty: Ty::Filled {
                record,
                size,
                count: count.to_owned(),
            },
            out: true,
            pointer: false,
            spelling: String::new(),
        })
    }

    /// A pointer listed in [`SINGLE`].
    fn single(&mut self, ty: Type<'tu>, function: &str, name: &str) -> Option<Param> {
        let canonical = ty.get_canonical_type();
        // A reference is not passed by address.
        if canonical.get_kind() != TypeKind::Pointer {
            return None;
        }
        let pointee = canonical.get_pointee_type()?;
        let &(.., single) = SINGLE.iter().find(|s| s.0 == function && s.1 == name)?;
        if matches!(single, Single::Unused) {
            return Some(Param {
                name: name.to_owned(),
                ty: Ty::Null,
                out: false,
                pointer: true,
                spelling: String::new(),
            });
        }
        let value = self.value(pointee)?;
        let spelling = match &value {
            Ty::Scalar(Scalar::Enum(e)) => e.clone(),
            _ => pointee
                .get_canonical_type()
                .get_display_name()
                .trim_start_matches("const ")
                .to_owned(),
        };
        let (ty, out) = match (single, value) {
            (Single::In, value @ (Ty::Scalar(_) | Ty::Guid)) => (value, false),
            (Single::Out, value @ (Ty::Scalar(_) | Ty::Guid)) if !pointee.is_const_qualified() => {
                (value, true)
            }
            (Single::Optional, Ty::Scalar(s)) => (Ty::OptionalScalar(s), false),
            _ => return None,
        };
        Some(Param {
            name: name.to_owned(),
            ty,
            out,
            pointer: true,
            spelling,
        })
    }

    /// A `char *` parameter listed in [`CHARS`].
    fn chars(&self, ty: Type<'tu>, function: &str, name: &str) -> Option<Param> {
        let pointee = ty.get_canonical_type().get_pointee_type()?;
        if !matches!(pointee.get_kind(), TypeKind::CharS | TypeKind::CharU) {
            return None;
        }
        let (.., chars) = CHARS
            .iter()
            .find(|(f, p, _)| *f == function && *p == name)?;
        let ty = match *chars {
            Chars::In if pointee.is_const_qualified() => Ty::CStr,
            Chars::Out(size) if !pointee.is_const_qualified() => Ty::CharBuffer(size),
            Chars::Unused => Ty::Null,
            _ => return None,
        };
        Some(Param {
            name: name.to_owned(),
            out: matches!(ty, Ty::CharBuffer(_)),
            ty,
            pointer: true,
            spelling: String::new(),
        })
    }

    fn param(&mut self, ty: Type<'tu>, name: &str) -> Option<Param> {
        let canonical = ty.get_canonical_type();
        let (inner, pointer, indirect) = match canonical.get_kind() {
            TypeKind::Pointer => (ty.get_canonical_type().get_pointee_type()?, true, true),
            TypeKind::LValueReference => (canonical.get_pointee_type()?, false, true),
            _ => (canonical, false, false),
        };
        let out = indirect && !inner.is_const_qualified();
        let value = match self.value(inner) {
            Some(value) => value,
            None => self.container(inner, out)?,
        };
        // A pointer to numbers is often an array whose length the types do not show.
        if pointer && matches!(value, Ty::Scalar(_)) {
            let lower = name.to_ascii_lowercase();
            // "status" is singular, and enums named so are single values.
            let plural = lower.ends_with('s')
                && !(matches!(value, Ty::Scalar(Scalar::Enum(_))) && lower.ends_with("status"));
            if !out || plural || lower.contains("list") || lower.contains("array") {
                return None;
            }
        }
        // The same goes for pointers to structs with a plural name (`API_Coord* coords`).
        if pointer && matches!(value, Ty::Record(_) | Ty::Guid) {
            let lower = name.to_ascii_lowercase();
            if ["coords", "guids", "array", "list", "points"]
                .iter()
                .any(|s| lower.ends_with(s))
            {
                return None;
            }
        }
        let mut spelling = inner
            .get_canonical_type()
            .get_display_name()
            .trim_start_matches("const ")
            .to_owned();
        if let Ty::Scalar(Scalar::Enum(e)) = &value {
            spelling = e.clone();
        }
        Some(Param {
            name: name.to_owned(),
            ty: value,
            out,
            pointer,
            spelling,
        })
    }

    /// A container of representable types. Only flat ones can be passed in.
    fn container(&mut self, ty: Type<'tu>, out: bool) -> Option<Ty> {
        let canonical = ty.get_canonical_type();
        let shape = match self.std_vector(canonical) {
            Some(shape) if out => shape,
            Some(_) => return None,
            None => self.shape(canonical)?,
        };
        let readable = match &shape {
            Shape::Array(e) | Shape::Set(e) => e.is_value(),
            Shape::Table(k, v) => k.is_value() && v.is_value(),
            Shape::Optional(_) => false,
            _ => return None,
        };
        if !out && !readable {
            return None;
        }
        let cpp = canonical
            .get_display_name()
            .trim_start_matches("const ")
            .to_owned();
        Some(Ty::Container(Box::new(shape), cpp))
    }

    /// A `std::vector` the callee fills. It reads like a `GS::Array`, but cannot be nested
    /// or passed in.
    fn std_vector(&mut self, ty: Type<'tu>) -> Option<Shape> {
        if ty.get_kind() != TypeKind::Record {
            return None;
        }
        let name = qualified(&ty.get_declaration()?);
        if !(name.starts_with("std::") && name.ends_with("::vector")) {
            return None;
        }
        let element = ty
            .get_template_argument_types()?
            .first()
            .copied()
            .flatten()?;
        let value = self.value(element)?;
        let supported = match &value {
            Ty::Scalar(_) | Ty::Guid => true,
            Ty::Record(r) => VECTOR_RECORDS.contains(&r.as_str()),
            _ => false,
        };
        supported.then(|| Shape::Array(Box::new(Shape::Value(value))))
    }

    fn shape(&mut self, ty: Type<'tu>) -> Option<Shape> {
        let canonical = ty.get_canonical_type();
        if canonical.get_kind() == TypeKind::Record {
            let name = qualified(&canonical.get_declaration()?);
            // Non-type arguments, such as the capacity of `ArrayFB`, are `None`.
            let args: Vec<Type<'tu>> = canonical
                .get_template_argument_types()
                .unwrap_or_default()
                .into_iter()
                .flatten()
                .collect();
            match (name.as_str(), args.as_slice()) {
                ("GS::Guid", _) => return Some(Shape::GsGuid),
                ("GS::Pair", &[a, b, ..]) => {
                    return Some(Shape::Pair(self.element(a)?, self.element(b)?));
                }
                ("GS::Array", &[e, ..]) => return Some(Shape::Array(self.element(e)?)),
                ("GS::HashSet", &[e, ..]) => return Some(Shape::Set(self.element(e)?)),
                ("GS::HashTable", &[k, v, ..]) => {
                    return Some(Shape::Table(self.element(k)?, self.element(v)?));
                }
                ("GS::ArrayFB", &[e, ..]) => {
                    let spelling = canonical.get_display_name();
                    let size = spelling.trim_end_matches('>').rsplit(", ").next()?;
                    let size = size.trim_end_matches(['U', 'L']).parse().ok()?;
                    return Some(Shape::Fixed(self.element(e)?, size));
                }
                (n, &[e]) if n.starts_with("std::") && n.ends_with("::optional") => {
                    let value = self.element(e)?;
                    return matches!(*value, Shape::Value(Ty::Record(_)))
                        .then(|| Shape::Optional(value));
                }
                _ => {}
            }
        }
        match self.value(canonical)? {
            ty @ (Ty::Scalar(_) | Ty::Guid | Ty::UniString | Ty::Record(_)) => {
                Some(Shape::Value(ty))
            }
            _ => None,
        }
    }

    /// What a container can hold.
    fn element(&mut self, ty: Type<'tu>) -> Option<Box<Shape>> {
        self.shape(ty)
            .filter(|s| !matches!(s, Shape::Table(..) | Shape::Set(_) | Shape::Optional(_)))
            .map(Box::new)
    }

    /// Classifies a by-value type.
    fn value(&mut self, ty: Type<'tu>) -> Option<Ty> {
        use TypeKind::*;
        let canonical = ty.get_canonical_type();
        let bits = || canonical.get_sizeof().ok().map(|s| (s * 8) as u8);
        let scalar = match canonical.get_kind() {
            Bool => Scalar::Bool,
            SChar | Short | Int | Long | LongLong => Scalar::Int {
                bits: bits()?,
                signed: true,
            },
            UChar | UShort | UInt | ULong | ULongLong => Scalar::Int {
                bits: bits()?,
                signed: false,
            },
            Float => Scalar::Float,
            Double => Scalar::Double,
            Enum => {
                let decl = canonical.get_declaration()?;
                if decl.get_name().is_none()
                    || decl
                        .get_accessibility()
                        .is_some_and(|a| a != Accessibility::Public)
                {
                    return None;
                }
                Scalar::Enum(qualified(&decl))
            }
            Record => return self.record_type(canonical),
            _ => return None,
        };
        Some(Ty::Scalar(scalar))
    }

    fn record_type(&mut self, ty: Type<'tu>) -> Option<Ty> {
        let decl = ty.get_declaration()?;
        match qualified(&decl).as_str() {
            "API_Guid" => Some(Ty::Guid),
            "GS::UniString" => Some(Ty::UniString),
            "IO::Location" => Some(Ty::Location),
            "GS::Array" => {
                let element = ty
                    .get_template_argument_types()?
                    .first()
                    .copied()
                    .flatten()?;
                match self.value(element)? {
                    Ty::Guid => Some(Ty::GuidArray),
                    Ty::Location => Some(Ty::LocationArray),
                    Ty::Record(name) => Some(Ty::RecordArray(name)),
                    _ => None,
                }
            }
            name => {
                if !self.definitions.contains_key(name) {
                    return None;
                }
                self.wanted.insert(name.to_owned());
                Some(Ty::Record(name.to_owned()))
            }
        }
    }

    fn record(&mut self, entity: &Entity<'tu>, name: &str) -> crate::model::Record {
        let children = entity.get_children();
        let constructors: Vec<_> = children
            .iter()
            .filter(|c| c.get_kind() == EntityKind::Constructor)
            .collect();
        let has_default = constructors.iter().any(|c| {
            c.get_accessibility() == Some(Accessibility::Public)
                && c.get_arguments()
                    .unwrap_or_default()
                    .iter()
                    .all(has_default_value)
        });
        let is_union = entity.get_kind() == EntityKind::UnionDecl;
        let abstract_class = children.iter().any(|c| c.is_pure_virtual_method());
        let mut fields = Vec::new();
        for field in &children {
            if field.get_kind() != EntityKind::FieldDecl
                || field
                    .get_accessibility()
                    .is_some_and(|a| a != Accessibility::Public)
                || field.is_bit_field()
            {
                continue;
            }
            let (Some(field_name), Some(ty)) = (field.get_name(), field.get_type()) else {
                continue;
            };
            if field_name.starts_with("filler") || field_name.starts_with("reserved") {
                continue;
            }
            // Nothing to assign, and nothing the other accessors can do with a `const` field.
            let constant = ty.get_canonical_type().is_const_qualified();
            if let Some(ty) = self.field(ty, is_union || self.in_union.contains(name))
                && !constant
            {
                fields.push(Field {
                    name: field_name,
                    ty,
                    doc: documentation(field),
                });
            }
        }
        crate::model::Record {
            name: name.to_owned(),
            is_union,
            constructible: !abstract_class && (is_union || constructors.is_empty() || has_default),
            fields,
            doc: documentation(entity),
        }
    }

    /// How a struct field is exposed. With `in_union`, fields added after the first ones are
    /// left out if reading them follows a pointer.
    fn field(&mut self, ty: Type<'tu>, in_union: bool) -> Option<FieldTy> {
        let canonical = ty.get_canonical_type();
        match canonical.get_kind() {
            TypeKind::ConstantArray => {
                let element = canonical.get_element_type()?;
                if element.get_canonical_type().get_kind() == TypeKind::CharS {
                    return Some(FieldTy::CString);
                }
                if ty
                    .get_element_type()
                    .is_some_and(|e| e.get_display_name().ends_with("uchar_t"))
                {
                    return Some(FieldTy::UString);
                }
                let size = canonical.get_size()?;
                match self.value(element)? {
                    value @ (Ty::Scalar(_) | Ty::Guid | Ty::Record(_)) => {
                        Some(FieldTy::Fixed(value, size))
                    }
                    _ => None,
                }
            }
            TypeKind::Pointer => {
                let pointee = canonical.get_pointee_type()?;
                if in_union || pointee.is_const_qualified() {
                    return None;
                }
                let pointee = pointee.get_canonical_type();
                if pointee.get_kind() != TypeKind::Record {
                    return None;
                }
                match qualified(&pointee.get_declaration()?).as_str() {
                    "IO::Location" => Some(FieldTy::Pointer(Ty::Location)),
                    "GS::UniString" => Some(FieldTy::Pointer(Ty::UniString)),
                    _ => None,
                }
            }
            // Plain `char` fields hold small numbers and flags.
            TypeKind::CharS | TypeKind::CharU => Some(FieldTy::Value(Ty::Scalar(Scalar::Int {
                bits: 8,
                signed: true,
            }))),
            TypeKind::Record => self.record_field(canonical, in_union),
            _ => self.value(ty).map(FieldTy::Value),
        }
    }

    fn record_field(&mut self, ty: Type<'tu>, in_union: bool) -> Option<FieldTy> {
        let argument = || -> Option<Type<'tu>> {
            ty.get_template_argument_types()?.first().copied().flatten()
        };
        match qualified(&ty.get_declaration()?).as_str() {
            "APIOptional" => {
                let value = argument()?.get_canonical_type();
                let is_variant = value
                    .get_declaration()
                    .is_some_and(|d| qualified(&d) == "APIVariant");
                let alternatives = if is_variant {
                    self.alternatives(&value.get_display_name())?
                } else {
                    match self.value(value)? {
                        value @ (Ty::Scalar(_) | Ty::Record(_)) => vec![value],
                        _ => return None,
                    }
                };
                Some(FieldTy::Overridden(alternatives))
            }
            "GS::Optional" => {
                let shape = self.shape(argument()?)?;
                let follows = !matches!(shape, Shape::Value(Ty::Scalar(_) | Ty::Guid));
                // Copying a memo would share its handles.
                if shape.holds("API_ElementMemo") || (in_union && follows) {
                    return None;
                }
                matches!(
                    shape,
                    Shape::Value(_) | Shape::GsGuid | Shape::Array(_) | Shape::Set(_)
                )
                .then_some(FieldTy::Optional(shape))
            }
            "GS::Array" | "GS::HashSet" | "GS::HashTable" => {
                if matches!(self.value(ty), Some(Ty::GuidArray)) {
                    return Some(FieldTy::Value(Ty::GuidArray));
                }
                let shape = self.shape(ty)?;
                (!in_union && !shape.holds("API_ElementMemo")).then_some(FieldTy::Container(shape))
            }
            "GS::Guid" => Some(FieldTy::GsGuid),
            _ => match self.value(ty)? {
                Ty::Location if in_union => None,
                value => Some(FieldTy::Value(value)),
            },
        }
    }

    /// The two `APIVariant`s the DevKit uses: a pen or attribute index, or else a color.
    fn alternatives(&mut self, spelling: &str) -> Option<Vec<Ty>> {
        let (first, second) = spelling
            .strip_suffix('>')?
            .split_once('<')?
            .1
            .split_once(", ")?;
        let first = match first {
            "short" => Ty::Scalar(Scalar::Int {
                bits: 16,
                signed: true,
            }),
            "API_AttributeIndex" => Ty::Record(first.to_owned()),
            _ => return None,
        };
        if second != "API_RGBColor" {
            return None;
        }
        let alternatives = vec![first, Ty::Record(second.to_owned())];
        for ty in &alternatives {
            if let Ty::Record(name) = ty {
                self.definitions.get(name)?;
                self.wanted.insert(name.clone());
            }
        }
        Some(alternatives)
    }
}
