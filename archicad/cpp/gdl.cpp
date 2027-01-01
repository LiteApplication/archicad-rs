#include "cpp/gdl.h"
#include "archicad/src/gdl/bridge.rs.h"

#include <cmath>

namespace {
// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

API_ElemTypeID typeOf(const API_Elem_Head &head) {
#if defined(ServerMainVers_2600)
    return head.type.typeID;
#else
    return head.typeID;
#endif
}

// An element made from a library part, whose parameters are in the memo.
API_Element libraryElement(const ArcGuid &guid) {
    API_Element element = {};
    element.header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_Get(&element));
    const API_ElemTypeID type = typeOf(element.header);
    if (type != API_ObjectID && type != API_LampID && type != API_WindowID && type != API_DoorID &&
        type != API_SkylightID)
        throw std::runtime_error("the element is not an object, lamp, window, door or skylight");
    return element;
}

std::size_t count(API_AddParType **params) {
    if (params == nullptr)
        return 0;
    return static_cast<std::size_t>(BMGetHandleSize(reinterpret_cast<GSHandle>(params))) / sizeof(API_AddParType);
}

bool isText(const API_AddParType &param) { return param.typeID == APIParT_CString; }

// Titles, separators and dictionaries have no value the library can read.
bool hasValue(const API_AddParType &param) {
    return param.typeID != APIParT_Separator && param.typeID != APIParT_Title &&
           param.typeID != APIParT_Dictionary && param.typeID != API_ZombieParT;
}

ArcGdlParameter read(const API_AddParType &param) {
    ArcGdlParameter out = {};
    out.name = rust::String::lossy(param.name);
    out.label = arc::str(GS::UniString(param.uDescname));
    out.kind = static_cast<std::int32_t>(param.typeID);
    out.hidden = (param.flags & API_ParFlg_Hidden) != 0;
    out.array = param.typeMod == API_ParArray;
    if (!out.array) {
        out.rows = out.columns = 1;
        if (isText(param))
            out.texts.push_back(arc::str(GS::UniString(param.value.uStr)));
        else
            out.numbers.push_back(param.value.real);
        return out;
    }
    out.rows = param.dim1;
    out.columns = param.dim2;
    if (param.value.array == nullptr) {
        out.rows = 0;
        return out;
    }
    const std::size_t items = static_cast<std::size_t>(param.dim1) * static_cast<std::size_t>(param.dim2);
    const std::size_t size = static_cast<std::size_t>(BMGetHandleSize(param.value.array));
    if (isText(param)) {
        // The strings follow each other, each with its terminating zero.
        const GS::uchar_t *text = reinterpret_cast<const GS::uchar_t *>(*param.value.array);
        const std::size_t units = size / sizeof(GS::uchar_t);
        std::size_t at = 0;
        for (std::size_t i = 0; i < items; ++i) {
            std::size_t end = at;
            while (end < units && text[end] != 0)
                ++end;
            if (end >= units)
                throw std::runtime_error("an array parameter is shorter than its dimensions");
            out.texts.push_back(arc::str(GS::UniString(text + at)));
            at = end + 1;
        }
    } else {
        if (size / sizeof(double) < items)
            throw std::runtime_error("an array parameter is shorter than its dimensions");
        const double *numbers = reinterpret_cast<const double *>(*param.value.array);
        for (std::size_t i = 0; i < items; ++i)
            out.numbers.push_back(numbers[i]);
    }
    return out;
}

API_AddParType *find(API_AddParType **params, const rust::String &name) {
    const std::string wanted(name.data(), name.size());
    for (std::size_t i = 0; i < count(params); ++i)
        if (wanted == (*params)[i].name)
            return &(*params)[i];
    return nullptr;
}

bool sameNumber(const API_AddParType &param, double wanted, double found) {
    double difference = wanted - found;
    if (param.typeID == APIParT_Angle)
        difference = std::remainder(difference, 2.0 * 3.14159265358979323846);
    return std::fabs(difference) <= 1e-6 * std::fmax(1.0, std::fabs(wanted));
}

// Archicad and the parameter script may ignore or replace a value without saying so.
void requireTaken(API_AddParType **params, const ArcGdlChange &change) {
    const std::string name(change.name.data(), change.name.size());
    const std::string failed = "parameter \"" + name +
                               "\" did not take the value: it is locked, or the library part does not allow it";
    const API_AddParType *param = find(params, change.name);
    if (param == nullptr)
        throw std::runtime_error(failed);
    const ArcGdlParameter found = read(*param);
    if (change.array && found.rows != change.rows)
        throw std::runtime_error(failed);
    if (found.numbers.size() != change.numbers.size() || found.texts.size() != change.texts.size())
        throw std::runtime_error(failed);
    for (std::size_t i = 0; i < change.numbers.size(); ++i)
        if (!sameNumber(*param, change.numbers[i], found.numbers[i]))
            throw std::runtime_error(failed);
    for (std::size_t i = 0; i < change.texts.size(); ++i)
        if (found.texts[i] != change.texts[i])
            throw std::runtime_error(failed);
}

#if defined(ServerMainVers_2700)
// Refuses the index of an attribute that does not exist, where the value is a new one.
void requireAttributes(const API_AddParType &param, const ArcGdlChange &change) {
    API_AttrTypeID type;
    switch (param.typeID) {
    case APIParT_LineTyp: type = API_LinetypeID; break;
    case APIParT_Mater: type = API_MaterialID; break;
    case APIParT_FillPat: type = API_FilltypeID; break;
    case APIParT_BuildingMaterial: type = API_BuildingMaterialID; break;
    case APIParT_Profile: type = API_ProfileID; break;
    default: return;
    }
    const ArcGdlParameter old = read(param);
    for (std::size_t i = 0; i < change.numbers.size(); ++i) {
        const double value = change.numbers[i];
        if (value <= 0 || (i < old.numbers.size() && old.numbers[i] == value))
            continue;
        API_Attribute attribute = {};
        attribute.header.typeID = type;
        attribute.header.index = ACAPI_CreateAttributeIndex(static_cast<Int32>(value));
        const GSErrCode err = ACAPI_Attribute_Get(&attribute);
        // Archicad allocates this one along with a surface.
        if (err == NoError && type == API_MaterialID)
            delete attribute.material.texture.fileLoc;
        if (err != NoError)
            throw std::runtime_error("there is no attribute with index " +
                                     std::to_string(static_cast<long long>(value)) + " for parameter \"" +
                                     param.name + "\"");
    }
}

// Changes one simple value of the open parameter list, which runs the parameter script.
void changeSimple(const API_AddParType &param, const ArcGdlChange &change) {
    API_ChangeParamType one = {};
    std::strncpy(one.name, param.name, sizeof(one.name) - 1);
    std::vector<GS::uchar_t> text;
    if (isText(param)) {
        const GS::UniString value = arc::uni(change.texts[0]);
        const GS::uchar_t *units = value.ToUStr().Get();
        text.assign(units, units + GS::ucslen32(units) + 1);
        one.uStrValue = text.data();
    } else {
        one.realValue = change.numbers[0];
        // Parameter lists hold angles in radians, but this function takes degrees.
        if (param.typeID == APIParT_Angle)
            one.realValue *= 180.0 / 3.14159265358979323846;
    }
    arc::check(ACAPI_LibraryPart_ChangeAParameter(&one));
}

// Replaces the values of an array, which may change its number of rows. The DevKit's
// Element_Test example edits the handle this way too.
void replaceArray(API_AddParType &param, const ArcGdlChange &change) {
    GSHandle handle = nullptr;
    const std::int32_t columns = param.dim2;
    if (isText(param)) {
        std::vector<GS::uchar_t> packed;
        for (const rust::String &item : change.texts) {
            const GS::UniString value = arc::uni(rust::Str(item.data(), item.size()));
            const GS::uchar_t *units = value.ToUStr().Get();
            packed.insert(packed.end(), units, units + GS::ucslen32(units) + 1);
        }
        handle = BMAllocateHandle(static_cast<GSSize>(packed.size() * sizeof(GS::uchar_t)), ALLOCATE_CLEAR, 0);
        if (handle == nullptr)
            throw std::runtime_error("out of memory");
        std::memcpy(*handle, packed.data(), packed.size() * sizeof(GS::uchar_t));
    } else {
        const std::size_t size = change.numbers.size() * sizeof(double);
        handle = BMAllocateHandle(static_cast<GSSize>(size), ALLOCATE_CLEAR, 0);
        if (handle == nullptr)
            throw std::runtime_error("out of memory");
        std::memcpy(*handle, change.numbers.data(), size);
    }
    if (param.value.array != nullptr)
        BMKillHandle(&param.value.array);
    param.value.array = handle;
    // The descriptions of the items belong to the old number of rows.
    if (param.dim1 != change.rows && param.arrayDescriptions != nullptr)
        BMKillHandle(&param.arrayDescriptions);
    param.dim1 = change.rows;
    param.dim2 = columns;
}

// Only one parameter list can be open; this closes it however the function ends.
struct OpenList {
    explicit OpenList(API_ParamOwnerType &owner) { arc::check(ACAPI_LibraryPart_OpenParameters(&owner)); }
    ~OpenList() { ACAPI_LibraryPart_CloseParameters(); }
};

struct ActParameters {
    API_GetParamsType data = {};
    ActParameters() { arc::check(ACAPI_LibraryPart_GetActParameters(&data)); }
    ~ActParameters() {
        if (data.params != nullptr)
            ACAPI_DisposeAddParHdl(&data.params);
    }
};
#endif
} // namespace

void arc::fitParams(API_AddParType **&params, const API_Elem_Head &head, Int32 libInd, double a, double b) {
    if (std::isnan(a) && std::isnan(b))
        return;
    const rust::String names[] = {"A", "B"};
    const double values[] = {a, b};
#if defined(ServerMainVers_2700)
    API_ParamOwnerType owner = {};
    owner.guid = head.guid;
    owner.type = head.type;
    if (head.guid == APINULLGuid)
        owner.libInd = libInd;
    // A part whose script cannot run here still gets the two values below.
    if (ACAPI_LibraryPart_OpenParameters(&owner) == NoError) {
        for (int i = 0; i < 2; ++i) {
            if (std::isnan(values[i]))
                continue;
            API_ChangeParamType one = {};
            std::strncpy(one.name, i == 0 ? "A" : "B", sizeof(one.name) - 1);
            one.realValue = values[i];
            ACAPI_LibraryPart_ChangeAParameter(&one); // refused for a locked parameter
        }
        API_GetParamsType current = {};
        if (ACAPI_LibraryPart_GetActParameters(&current) == NoError && current.params != nullptr) {
            ACAPI_DisposeAddParHdl(&params);
            params = current.params;
        }
        ACAPI_LibraryPart_CloseParameters();
    }
#endif
    for (int i = 0; i < 2; ++i) {
        API_AddParType *param = find(params, names[i]);
        if (param != nullptr && !std::isnan(values[i]))
            param->value.real = values[i];
    }
}

rust::Vec<ArcGdlParameter> arc_gdl_parameters(const ArcGuid &guid) {
    const API_Element element = libraryElement(guid);
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_AddPars));
    rust::Vec<ArcGdlParameter> out;
    for (std::size_t i = 0; i < count(memo.data.params); ++i)
        if (hasValue((*memo.data.params)[i]))
            out.push_back(read((*memo.data.params)[i]));
    return out;
}

void arc_gdl_set(const ArcGuid &guid, rust::Slice<const ArcGdlChange> changes) {
#if defined(ServerMainVers_2700)
    API_Element element = libraryElement(guid);
    const API_ElemTypeID type = typeOf(element.header);
    Memo memo;
    double oldA = 0, oldB = 0, a = 0, b = 0;
    {
        API_ParamOwnerType owner = {};
        owner.guid = element.header.guid;
        owner.type = element.header.type;
        OpenList open(owner);
        {
            ActParameters before;
            oldA = before.data.a;
            oldB = before.data.b;
            for (const ArcGdlChange &change : changes) {
                const API_AddParType *param = find(before.data.params, change.name);
                if (param == nullptr)
                    throw std::runtime_error("the library part no longer has this parameter");
                requireAttributes(*param, change);
            }
        }
        for (const ArcGdlChange &change : changes) {
            if (change.array)
                continue;
            ActParameters current;
            const API_AddParType *param = find(current.data.params, change.name);
            if (param == nullptr)
                throw std::runtime_error("the library part no longer has this parameter");
            changeSimple(*param, change);
        }
        ActParameters after;
        for (const ArcGdlChange &change : changes) {
            if (!change.array)
                requireTaken(after.data.params, change);
        }
        for (const ArcGdlChange &change : changes) {
            if (!change.array)
                continue;
            API_AddParType *param = find(after.data.params, change.name);
            if (param == nullptr || param->typeMod != API_ParArray)
                throw std::runtime_error("the library part no longer has this array parameter");
            replaceArray(*param, change);
        }
        a = after.data.a;
        b = after.data.b;
        memo.data.params = after.data.params;
        after.data.params = nullptr; // now freed with the memo
    }

    // The parameter script may have changed the size too.
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    const bool newA = a > 0 && std::fabs(a - oldA) > 1e-9;
    const bool newB = b > 0 && std::fabs(b - oldB) > 1e-9;
    if (type == API_WindowID || type == API_DoorID) {
        // Doors share the layout of windows.
        if (newA) {
            element.window.openingBase.width = a;
            ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.width);
        }
        if (newB) {
            element.window.openingBase.height = b;
            ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.height);
        }
    } else if (type == API_SkylightID) {
        if (newA) {
            element.skylight.openingBase.width = a;
            ACAPI_ELEMENT_MASK_SET(mask, API_SkylightType, openingBase.width);
        }
        if (newB) {
            element.skylight.openingBase.height = b;
            ACAPI_ELEMENT_MASK_SET(mask, API_SkylightType, openingBase.height);
        }
    } else {
        // Lamps share the layout of objects.
        if (newA) {
            element.object.xRatio = a;
            ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, xRatio);
        }
        if (newB) {
            element.object.yRatio = b;
            ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, yRatio);
        }
    }
    arc::check(ACAPI_Element_Change(&element, &mask, &memo.data, APIMemoMask_AddPars, true));

    Memo written;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &written.data, APIMemoMask_AddPars));
    for (const ArcGdlChange &change : changes)
        requireTaken(written.data.params, change);
#else
    throw std::runtime_error("setting library part parameters needs Archicad 27 or later");
#endif
}
