#include "cpp/properties.h"
#include "archicad/src/properties/bridge.rs.h"

#include <cmath>

namespace {
PropertyKind kindOf(API_VariantType type) {
    switch (type) {
    case API_PropertyBooleanValueType:
        return PropertyKind::Boolean;
    case API_PropertyIntegerValueType:
        return PropertyKind::Integer;
    case API_PropertyRealValueType:
        return PropertyKind::Number;
    case API_PropertyStringValueType:
    case API_PropertyGuidValueType:
        return PropertyKind::Text;
    default:
        return PropertyKind::Other;
    }
}

PropertyValueRaw toRaw(const API_Variant &variant) {
    PropertyValueRaw raw{};
    raw.kind = kindOf(variant.type);
    switch (variant.type) {
    case API_PropertyBooleanValueType:
        raw.boolean = variant.boolValue;
        break;
    case API_PropertyIntegerValueType:
        raw.integer = variant.intValue;
        break;
    case API_PropertyRealValueType:
        raw.number = variant.doubleValue;
        break;
    case API_PropertyStringValueType:
        raw.text = arc::str(variant.uniStringValue);
        break;
    case API_PropertyGuidValueType:
        raw.text = arc::str(APIGuid2GSGuid(variant.guidValue).ToUniString());
        break;
    default:
        break;
    }
    return raw;
}

bool same(const PropertyValueRaw &a, const PropertyValueRaw &b) {
    if (a.kind != b.kind)
        return false;
    switch (a.kind) {
    case PropertyKind::Boolean:
        return a.boolean == b.boolean;
    case PropertyKind::Integer:
        return a.integer == b.integer;
    case PropertyKind::Number:
        return a.number == b.number;
    default:
        return a.text == b.text;
    }
}

std::string label(const PropertyValueRaw &value) {
    switch (value.kind) {
    case PropertyKind::Boolean:
        return value.boolean ? "true" : "false";
    case PropertyKind::Integer:
        return std::to_string(value.integer);
    case PropertyKind::Number:
        return std::to_string(value.number);
    default:
        return std::string(value.text.data(), value.text.size());
    }
}

bool isChoice(const API_PropertyDefinition &definition) {
    return definition.collectionType == API_PropertySingleChoiceEnumerationCollectionType ||
           definition.collectionType == API_PropertyMultipleChoiceEnumerationCollectionType;
}

bool isList(const API_PropertyDefinition &definition) {
    return definition.collectionType == API_PropertyListCollectionType ||
           definition.collectionType == API_PropertyMultipleChoiceEnumerationCollectionType;
}

// Choices are stored by their key; people know them by what is displayed.
PropertyValueRaw readVariant(const API_PropertyDefinition &definition, const API_Variant &variant) {
    PropertyValueRaw raw = toRaw(variant);
    if (isChoice(definition)) {
        for (const API_SingleEnumerationVariant &option : definition.possibleEnumValues) {
            if (same(toRaw(option.keyVariant), raw))
                return toRaw(option.displayVariant);
        }
    }
    return raw;
}

API_Variant makeVariant(const API_PropertyDefinition &definition, const PropertyValueRaw &value) {
    if (isChoice(definition)) {
        for (const API_SingleEnumerationVariant &option : definition.possibleEnumValues) {
            const bool nonLocalized = value.kind == PropertyKind::Text && option.nonLocalizedValue.HasValue() &&
                                      arc::str(option.nonLocalizedValue.Get()) == value.text;
            if (nonLocalized || same(toRaw(option.displayVariant), value))
                return option.keyVariant;
        }
        throw std::runtime_error("\"" + label(value) + "\" is not one of the choices of this property");
    }

    API_Variant variant = {};
    variant.type = definition.valueType;
    switch (definition.valueType) {
    case API_PropertyBooleanValueType:
        if (value.kind != PropertyKind::Boolean)
            throw std::runtime_error("this property takes a boolean");
        variant.boolValue = value.boolean;
        break;
    case API_PropertyIntegerValueType:
        if (value.kind != PropertyKind::Integer)
            throw std::runtime_error("this property takes an integer");
        variant.intValue = value.integer;
        break;
    case API_PropertyRealValueType:
        if (value.kind == PropertyKind::Integer)
            variant.doubleValue = value.integer;
        else if (value.kind == PropertyKind::Number && std::isfinite(value.number))
            variant.doubleValue = value.number;
        else
            throw std::runtime_error("this property takes a finite number");
        break;
    case API_PropertyStringValueType:
        if (value.kind != PropertyKind::Text)
            throw std::runtime_error("this property takes text");
        variant.uniStringValue = arc::uni(value.text);
        break;
    default:
        throw std::runtime_error("values of this type cannot be set");
    }
    return variant;
}

API_Property read(const ArcGuid &element, const ArcGuid &property) {
    API_Property out;
    arc::check(ACAPI_Element_GetPropertyValue(arc::toApi(element), arc::toApi(property), out));
    return out;
}
} // namespace

rust::Vec<PropertyDefinitionRaw> arc_property_definitions(const ArcGuid &element) {
    GS::Array<API_PropertyDefinition> definitions;
    arc::check(ACAPI_Element_GetPropertyDefinitions(arc::toApi(element), API_PropertyDefinitionFilter_All, definitions));

    GS::HashTable<API_Guid, GS::UniString> groups;
    rust::Vec<PropertyDefinitionRaw> out;
    for (const API_PropertyDefinition &definition : definitions) {
        if (!groups.ContainsKey(definition.groupGuid)) {
            API_PropertyGroup group;
            group.guid = definition.groupGuid;
            // A group that cannot be read only costs its name.
            const bool found = ACAPI_Property_GetPropertyGroup(group) == NoError;
            groups.Add(definition.groupGuid, found ? group.name : GS::UniString());
        }
        PropertyDefinitionRaw raw{};
        raw.id = arc::fromApi(definition.guid);
        raw.group = arc::str(groups[definition.groupGuid]);
        raw.name = arc::str(definition.name);
        raw.kind = kindOf(definition.valueType);
        raw.list = isList(definition);
        raw.choice = isChoice(definition);
        if (raw.choice) {
            for (const API_SingleEnumerationVariant &option : definition.possibleEnumValues)
                raw.choices.push_back(label(toRaw(option.displayVariant)));
        }
        raw.editable = definition.canValueBeEditable;
        raw.built_in = definition.definitionType != API_PropertyCustomDefinitionType;
        out.push_back(std::move(raw));
    }
    return out;
}

PropertyReadingRaw arc_property_get(const ArcGuid &element, const ArcGuid &property) {
    const API_Property found = read(element, property);
    PropertyReadingRaw out{};
    out.list = isList(found.definition);
    if (found.status != API_Property_HasValue || found.value.variantStatus != API_VariantStatusNormal)
        return out;
    if (out.list) {
        for (const API_Variant &variant : found.value.listVariant.variants)
            out.values.push_back(readVariant(found.definition, variant));
    } else {
        out.values.push_back(readVariant(found.definition, found.value.singleVariant.variant));
    }
    return out;
}

rust::String arc_property_display(const ArcGuid &element, const ArcGuid &property) {
    const API_Property found = read(element, property);
    GS::UniString text;
    if (found.status == API_Property_HasValue)
        arc::check(ACAPI_Property_GetPropertyValueString(found, &text));
    return arc::str(text);
}

void arc_property_set(const ArcGuid &element, const ArcGuid &property, bool list,
                      rust::Slice<const PropertyValueRaw> values) {
    API_Property changed = read(element, property);
    if (changed.status == API_Property_NotAvailable)
        throw std::runtime_error("this property is not available for this element");
    if (!changed.definition.canValueBeEditable)
        throw std::runtime_error("this property is read-only");
    if (list != isList(changed.definition))
        throw std::runtime_error(list ? "this property takes a single value, not a list"
                                      : "this property takes a list of values");

    changed.isDefault = false;
    changed.value = API_PropertyValue();
    if (list) {
        for (const PropertyValueRaw &value : values)
            changed.value.listVariant.variants.Push(makeVariant(changed.definition, value));
    } else {
        changed.value.singleVariant.variant = makeVariant(changed.definition, values[0]);
    }
    arc::check(ACAPI_Element_SetProperty(arc::toApi(element), changed));
}
