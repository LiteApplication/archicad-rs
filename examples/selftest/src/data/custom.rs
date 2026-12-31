//! User-defined properties of every kind. The library cannot define properties, so the
//! generated API does, in a group that is removed again.

use archicad::Result;

use crate::harness::Tester;

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("user-defined properties of every kind", || every_kind(spot));
}

archicad::native_only! {
    use std::pin::Pin;

    use archicad::Guid;
    use archicad::api::enums::{
        PropertyCollectionType as Collection, PropertyDefinitionType, PropertyGroupType,
        PropertyMeasureType, VariantStatus, VariantType,
    };
    use archicad::api::{self, classification, element, property};
    use archicad::properties::{self, Value, ValueType};
    use archicad::{Error, create, undoable};

    use crate::harness::ensure;

    const GROUP: &str = "archicad-rs selftest";
    /// The keys of the two options, which only have to differ.
    const RED: Guid = Guid { bytes: [1; 16] };
    const GREEN: Guid = Guid { bytes: [2; 16] };

    fn every_kind((x, y): (f64, f64)) -> Result<()> {
        let mut wall = Guid::NULL;
        undoable!("Selftest wall", {
            wall = create!(Wall {
                from: (x, y),
                to: (x + 5.0, y)
            })?;
        })?;
        let item = classified(wall)?;
        // Left over if an earlier run crashed.
        remove_groups()?;
        let result = define_and_check(wall, item);
        let removed = remove_groups();
        result?;
        removed?;
        ensure!(
            !properties::definitions(wall)?.iter().any(|p| p.group == GROUP),
            "the properties were not removed"
        );
        Ok(())
    }

    /// A classification item of the element, giving it one if it has none: custom
    /// properties are only available to classified elements.
    fn classified(element_guid: Guid) -> Result<Guid> {
        let (mut systems, mut items) = (Vec::new(), Vec::new());
        element::get_classification_items(&element_guid, &mut systems, &mut items)?;
        if let Some(&item) = items.first() {
            return Ok(item);
        }
        let mut systems = api::ClassificationSystem::list();
        classification::get_classification_systems(systems.pin_mut())?;
        for system in systems.iter() {
            let mut roots = api::ClassificationItem::list();
            classification::get_classification_system_root_items(&system.guid(), roots.pin_mut())?;
            let Some(item) = roots.iter().next().map(|root| root.guid()) else {
                continue;
            };
            undoable!("Selftest classify", {
                element::add_classification_item(&element_guid, &item)?;
            })?;
            let (mut systems, mut items) = (Vec::new(), Vec::new());
            element::get_classification_items(&element_guid, &mut systems, &mut items)?;
            ensure!(items.contains(&item), "the classification was not added: {items:?}");
            return Ok(item);
        }
        Err(Error::Other("the project has no classification".into()))
    }

    fn remove_groups() -> Result<()> {
        let mut groups = api::PropertyGroup::list();
        property::get_property_groups(groups.pin_mut())?;
        for group in groups.iter().filter(|g| g.name() == GROUP) {
            let guid = group.guid();
            undoable!("Selftest remove properties", {
                property::delete_property_group(&guid)?;
            })?;
        }
        Ok(())
    }

    /// Creates a property. `default` fills in its default value.
    fn define(
        group: Guid,
        item: Guid,
        name: &str,
        collection: i32,
        value_type: i32,
        default: impl FnOnce(Pin<&mut api::PropertyValue>),
    ) -> Result<()> {
        let mut definition = api::PropertyDefinition::new();
        definition.pin_mut().set_groupGuid(&group);
        definition.pin_mut().set_name(name);
        definition
            .pin_mut()
            .set_definitionType(PropertyDefinitionType::PropertyCustomDefinitionType);
        definition.pin_mut().set_collectionType(collection);
        definition.pin_mut().set_valueType(value_type);
        definition
            .pin_mut()
            .set_measureType(PropertyMeasureType::PropertyDefaultMeasureType);
        definition.pin_mut().set_canValueBeEditable(true);
        definition.pin_mut().set_availability(&vec![item]);
        let choice = collection == Collection::PropertySingleChoiceEnumerationCollectionType
            || collection == Collection::PropertyMultipleChoiceEnumerationCollectionType;
        if choice {
            let mut options = api::SingleEnumerationVariant::list();
            for (key, label) in [(RED, "Red"), (GREEN, "Green")] {
                let mut option = api::SingleEnumerationVariant::new();
                let mut variant = option.pin_mut().keyVariant_mut();
                variant.as_mut().set_type_(VariantType::PropertyGuidValueType);
                variant.as_mut().set_guidValue(&key);
                let mut variant = option.pin_mut().displayVariant_mut();
                variant.as_mut().set_type_(VariantType::PropertyStringValueType);
                variant.as_mut().set_uniStringValue(label);
                option.push(options.pin_mut());
            }
            definition.pin_mut().set_possibleEnumValues(&options);
        }
        let mut value = definition.pin_mut().defaultValue_mut().basicValue_mut();
        value.as_mut().set_variantStatus(VariantStatus::VariantStatusNormal);
        default(value);
        undoable!("Selftest define property", {
            property::create_property_definition(definition.pin_mut())?;
        })
    }

    fn single(value: Pin<&mut api::PropertyValue>, value_type: i32) -> Pin<&mut api::Variant> {
        let mut variant = value.singleVariant_mut().variant_mut();
        variant.as_mut().set_type_(value_type);
        variant
    }

    /// Names the step an error of Archicad came from.
    fn at<T>(step: &str, result: Result<T>) -> Result<T> {
        result.map_err(|error| Error::Other(format!("{step}: {error}")))
    }

    fn define_and_check(wall: Guid, item: Guid) -> Result<()> {
        let mut group = api::PropertyGroup::new();
        group
            .pin_mut()
            .set_groupType(PropertyGroupType::PropertyCustomGroupType);
        group.pin_mut().set_name(GROUP);
        at("create the group", undoable!("Selftest property group", {
            property::create_property_group(group.pin_mut())?;
        }))?;
        let group = group.guid();

        let one = Collection::PropertySingleCollectionType;
        let boolean = VariantType::PropertyBooleanValueType;
        let integer = VariantType::PropertyIntegerValueType;
        let real = VariantType::PropertyRealValueType;
        let string = VariantType::PropertyStringValueType;
        // Every kind is tried, to tell which of them Archicad refuses.
        let mut failed = Vec::new();
        let mut check = |name: &str, result: Result<()>| {
            if let Err(error) = result {
                failed.push(format!("{name}: {error}"));
            }
        };
        check("boolean", define(group, item, "boolean", one, boolean, |v| {
            single(v, boolean).set_boolValue(false);
        }));
        check("integer", define(group, item, "integer", one, integer, |v| {
            single(v, integer).set_intValue(5);
        }));
        check("number", define(group, item, "number", one, real, |v| {
            single(v, real).set_doubleValue(0.5);
        }));
        check("text", define(group, item, "text", one, string, |v| {
            single(v, string).set_uniStringValue("default");
        }));
        check("undefined", define(group, item, "undefined", one, string, |mut v| {
            single(v.as_mut(), string);
            v.as_mut()
                .set_variantStatus(VariantStatus::VariantStatusUserUndefined);
        }));
        let list = Collection::PropertyListCollectionType;
        check("list", define(group, item, "list", list, string, |_| {}));
        let choice = Collection::PropertySingleChoiceEnumerationCollectionType;
        check("choice", define(group, item, "choice", choice, string, |v| {
            single(v, VariantType::PropertyGuidValueType).set_guidValue(&RED);
        }));
        let choices = Collection::PropertyMultipleChoiceEnumerationCollectionType;
        check("choices", define(group, item, "choices", choices, string, |_| {}));
        ensure!(failed.is_empty(), "not defined: {}", failed.join("; "));

        let find = |name: &str| at(name, properties::find(wall, GROUP, name));
        for (name, value_type, is_list, is_choice) in [
            ("boolean", ValueType::Boolean, false, false),
            ("integer", ValueType::Integer, false, false),
            ("number", ValueType::Number, false, false),
            ("text", ValueType::Text, false, false),
            ("undefined", ValueType::Text, false, false),
            ("list", ValueType::Text, true, false),
            ("choice", ValueType::Text, false, true),
            ("choices", ValueType::Text, true, true),
        ] {
            let found = find(name)?;
            ensure!(
                found.value_type == value_type
                    && found.list == is_list
                    && found.choice == is_choice
                    && found.editable
                    && !found.built_in,
                "{found:?}"
            );
            let options: &[&str] = if is_choice { &["Red", "Green"] } else { &[] };
            ensure!(found.choices == options, "{found:?}");
            ensure!(element::is_property_definition_available(&wall, &found.id)?);
        }

        let get = |name: &str| at(name, properties::get(wall, find(name)?.id));
        let display = |name: &str| at(name, properties::display(wall, find(name)?.id));
        let set = |name: &str, value: Value| -> Result<()> {
            let id = find(name)?.id;
            at(
                name,
                undoable!("Selftest set property", { properties::set(wall, id, value)? }),
            )
        };
        let expect = |name: &str, value: Value| -> Result<()> {
            let read = get(name)?;
            ensure!(
                read.as_ref() == Some(&value),
                "{name}: expected {value:?}, read {read:?}"
            );
            Ok(())
        };
        let refused = |name: &str, value: Value| -> Result<()> {
            let before = get(name)?;
            ensure!(set(name, value.clone()).is_err(), "{name} took {value:?}");
            ensure!(get(name)? == before, "{name} changed by a refused {value:?}");
            Ok(())
        };

        expect("boolean", false.into())?;
        expect("integer", 5.into())?;
        expect("number", 0.5.into())?;
        expect("text", "default".into())?;
        ensure!(get("undefined")?.is_none(), "read {:?}", get("undefined")?);

        set("boolean", true.into())?;
        expect("boolean", true.into())?;
        refused("boolean", 1.into())?;
        set("integer", 42.into())?;
        expect("integer", 42.into())?;
        refused("integer", 1.5.into())?;
        set("number", 2.5.into())?;
        expect("number", 2.5.into())?;
        // An integer is accepted for a number.
        set("number", 3.into())?;
        expect("number", 3.0.into())?;
        refused("number", f64::NAN.into())?;
        refused("number", f64::INFINITY.into())?;
        refused("number", "three".into())?;
        let text = String::from("Zürich 東京");
        set("text", text.clone().into())?;
        expect("text", text.clone().into())?;
        ensure!(display("text")? == text, "shown as {}", display("text")?);
        refused("text", true.into())?;
        refused("text", vec![Value::from("a")].into())?;

        let two = Value::from(vec![Value::from("a"), Value::from("b")]);
        set("list", two.clone())?;
        expect("list", two)?;
        set("list", Vec::<Value>::new().into())?;
        expect("list", Vec::<Value>::new().into())?;
        refused("list", "a".into())?;
        refused("list", vec![Value::List(Vec::new())].into())?;

        expect("choice", "Red".into())?;
        set("choice", "Green".into())?;
        expect("choice", "Green".into())?;
        ensure!(display("choice")? == "Green", "shown as {}", display("choice")?);
        refused("choice", "Blue".into())?;

        set("choices", vec![Value::from("Red"), Value::from("Green")].into())?;
        let read = get("choices")?;
        ensure!(
            matches!(&read, Some(Value::List(v))
                if v.len() == 2 && v.contains(&"Red".into()) && v.contains(&"Green".into())),
            "read {read:?}"
        );
        refused("choices", vec![Value::from("Blue")].into())?;
        refused("choices", "Red".into())
    }
}

archicad::without_host! {
    fn every_kind(_spot: (f64, f64)) -> Result<()> {
        Err(archicad::Error::NoHost)
    }
}
