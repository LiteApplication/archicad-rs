//! Reads the DevKit headers with libclang.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use clang::{Accessibility, Clang, Entity, EntityKind, EntityVisitResult, Index, Type, TypeKind};

use crate::doc;
use crate::model::*;

/// Functions that release memory the wrappers own, so calling them by hand is never needed.
const DENIED: &[&str] = &[];

struct Parser<'tu> {
    /// Definitions of `API_*` records, by name.
    definitions: HashMap<String, Entity<'tu>>,
    wanted: BTreeSet<String>,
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
                Some(ty @ (Ty::Scalar(_) | Ty::Guid | Ty::UniString)) => Ret::Value(ty),
                _ => return Err(format!("returns {}", result.get_display_name())),
            }
        };
        let arguments = entity.get_arguments().unwrap_or_default();
        let mut params = Vec::new();
        for (i, arg) in arguments.iter().enumerate() {
            let ty = arg.get_type().ok_or("untyped parameter")?;
            let mut param_name = arg.get_name().unwrap_or_default();
            if param_name.is_empty() {
                param_name = format!("arg{i}");
            }
            match self.param(ty, &param_name) {
                Some(p) => params.push(p),
                // A trailing parameter with a default can simply be left out.
                None if has_default_value(arg) => break,
                None => return Err(format!("parameter {param_name}: {}", ty.get_display_name())),
            }
        }
        Ok(Function {
            name: name.to_owned(),
            params,
            ret,
            doc: documentation(entity),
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
        let value = self.value(inner)?;
        // A pointer to numbers is often an array whose length the types do not show.
        if pointer && matches!(value, Ty::Scalar(_)) {
            let lower = name.to_ascii_lowercase();
            if !out || lower.ends_with('s') || lower.contains("list") || lower.contains("array") {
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
            "GS::Array" => {
                let element = ty
                    .get_template_argument_types()?
                    .first()
                    .copied()
                    .flatten()?;
                match self.value(element)? {
                    Ty::Guid => Some(Ty::GuidArray),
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
            let canonical = ty.get_canonical_type();
            let kind = if canonical.get_kind() == TypeKind::ConstantArray {
                match canonical
                    .get_element_type()
                    .map(|e| e.get_canonical_type().get_kind())
                {
                    Some(TypeKind::CharS) => Some(FieldTy::CString),
                    _ if ty
                        .get_element_type()
                        .is_some_and(|e| e.get_display_name().ends_with("uchar_t")) =>
                    {
                        Some(FieldTy::UString)
                    }
                    _ => None,
                }
            } else {
                self.value(ty).map(FieldTy::Value)
            };
            match kind {
                // Arrays of records are not exposed as fields yet.
                Some(FieldTy::Value(Ty::RecordArray(_))) | None => {}
                Some(ty) => fields.push(Field {
                    name: field_name,
                    ty,
                    doc: documentation(field),
                }),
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
}
