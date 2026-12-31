// Included first by every translation unit: GS allocators must come before anything else.
#pragma once
#if defined(_MSC_VER) && !defined(WINDOWS)
#define WINDOWS
#endif
#if defined(WINDOWS)
#include "Win32Interface.hpp"
#endif
#include "GSNew.hpp"
#include "GSMalloc.hpp"
#include "ACAPinc.h"
#include "Location.hpp"
#include "UniString.hpp"
#include "BuiltInLibrary.hpp"
#include "GSUnID.hpp"
#include "HashTable.hpp"

#include <cstdint>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

#include "rust/cxx.h"

struct ArcGuid {
    std::uint8_t bytes[16];
};
static_assert(sizeof(API_Guid) == sizeof(ArcGuid), "unexpected API_Guid layout");

// ACAPI_KeepInMemory only counts for the call it is made in: without repeating it, Archicad
// unloads the add-on after the next call. So every function that Archicad calls holds a Stay.
namespace arc {
inline bool stayWanted = false;

inline void keepLoaded() {
    stayWanted = true;
    ACAPI_KeepInMemory(true);
}

struct Stay {
    ~Stay() {
        if (stayWanted)
            ACAPI_KeepInMemory(true);
    }
};
} // namespace arc

// Turn every C++ exception into a Rust error instead of terminating Archicad.
namespace rust {
namespace behavior {
template <typename Try, typename Fail>
static void trycatch(Try &&func, Fail &&fail) noexcept try {
    func();
} catch (const std::exception &e) {
    fail(e.what());
} catch (...) {
    fail("unknown C++ exception");
}
} // namespace behavior
} // namespace rust

namespace arc {
inline API_Guid toApi(const ArcGuid &g) {
    API_Guid out;
    std::memcpy(&out, g.bytes, sizeof out);
    return out;
}
inline ArcGuid fromApi(const API_Guid &g) {
    ArcGuid out;
    std::memcpy(out.bytes, &g, sizeof g);
    return out;
}
inline GS::UniString uni(rust::Str s) {
    return GS::UniString(std::string(s.data(), s.size()).c_str(), CC_UTF8);
}
inline rust::String str(const GS::UniString &s) {
    auto utf8 = s.ToCStr(0, MaxUSize, CC_UTF8);
    return rust::String::lossy(utf8.Get());
}
inline void check(GSErrCode err) {
    if (err != NoError)
        throw std::runtime_error("ACAPI:" + std::to_string(static_cast<long long>(err)));
}
// Kinds found before, by the main GUID of a part or subtype.
using LibKinds = GS::HashTable<GS::Guid, API_LibTypeID>;

// The main GUID of a "{main}-{revision}" unique id, null for an empty one.
inline GS::Guid mainGuid(const char *unId) {
    return unId[0] == 0 ? GS::NULLGuid : GS::UnID(unId).GetMainGuid();
}

// The kind of a library part. Its typeID no longer tells: Archicad reports windows, lamps, labels
// and the rest as objects. The nearest built-in subtype among the part and its ancestors does.
// Zombie stands for "none of these": markers, titles and other general GDL objects.
inline API_LibTypeID kindOf(const API_LibPart &part, LibKinds &known) {
    // Pictures and macros have no subtype, and their typeID is right.
    if (part.typeID != APILib_ObjectID && part.typeID != API_ZombieLibID)
        return part.typeID;
    const BL::BuiltInLibraryMainGuidContainer &builtIn = BL::BuiltInLibraryMainGuidContainer::GetInstance();
    if (!builtIn.IsXMLLoaded())
        return part.typeID;
    static const struct {
        BL::BuiltInLibPartID subtype;
        API_LibTypeID kind;
    } subtypes[] = {
        {BL::BuiltInLibPartID::WindowWallLibPartID, APILib_WindowID},
        {BL::BuiltInLibPartID::DoorWallLibPartID, APILib_DoorID},
        {BL::BuiltInLibPartID::SkylightLibPartID, APILib_SkylightID},
        {BL::BuiltInLibPartID::LightLibPartID, APILib_LampID},
        {BL::BuiltInLibPartID::ZoneStampLibPartID, APILib_RoomID},
        {BL::BuiltInLibPartID::LabelLibPartID, APILib_LabelID},
        {BL::BuiltInLibPartID::OpeningSymbolLibPartID, APILib_OpeningSymbolID},
        {BL::BuiltInLibPartID::MarkerLibPartID, API_ZombieLibID},
        {BL::BuiltInLibPartID::DrawingTitleLibPartID, API_ZombieLibID},
        {BL::BuiltInLibPartID::ModelElementLibPartID, APILib_ObjectID},
        {BL::BuiltInLibPartID::DrawingSymbolLibPartID, APILib_ObjectID},
        // The root: nothing above matched.
        {BL::BuiltInLibPartID::GeneralGDLObjectLibPartID, API_ZombieLibID},
    };

    // Kept as it is if the chain of ancestors breaks off.
    API_LibTypeID kind = part.typeID;
    std::vector<GS::Guid> chain;
    API_LibPart current = part;
    for (int depth = 0; depth < 32; ++depth) {
        const GS::Guid id = mainGuid(current.ownUnID);
        if (id != GS::NULLGuid) {
            if (known.ContainsKey(id)) {
                kind = known[id];
                break;
            }
            chain.push_back(id);
        }
        const GS::Guid parent = mainGuid(current.parentUnID);
        bool found = false;
        for (const auto &each : subtypes) {
            const GS::Guid subtype = builtIn.GetMainGuid(each.subtype);
            if (id == subtype || parent == subtype) {
                kind = each.kind;
                found = true;
                break;
            }
        }
        if (found || parent == GS::NULLGuid || parent == id)
            break;
        if (known.ContainsKey(parent)) {
            kind = known[parent];
            break;
        }
        API_LibPart up = {};
        std::memcpy(up.ownUnID, current.parentUnID, sizeof up.ownUnID);
#if defined(ServerMainVers_2700)
        const GSErrCode err = ACAPI_LibraryPart_Search(&up, false);
#else
        const GSErrCode err = ACAPI_LibPart_Search(&up, false);
#endif
        delete up.location;
        up.location = nullptr;
        if (err != NoError && err != APIERR_MISSINGDEF)
            break;
        current = up;
    }
    for (const GS::Guid &id : chain)
        known.Add(id, kind);
    return kind;
}

// Fills "part" with the library part of this type and name; its location is left empty.
inline bool findLibPart(API_LibPart &part, API_LibTypeID type, rust::Str name) {
    const GS::UniString wanted = uni(name);
    part = {};
    part.typeID = type;
    GS::ucsncpy(part.docu_UName, wanted.ToUStr().Get(), API_UniLongNameLen - 1);
#if defined(ServerMainVers_2700)
    GSErrCode err = ACAPI_LibraryPart_Search(&part, false, true);
#else
    GSErrCode err = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    part.location = nullptr;
    LibKinds known;
    const bool searched = err == NoError;
    if (searched && kindOf(part, known) == type)
        return true;

    // The search may not know the subtypes, or miss listed parts, so go through the list too.
    const API_LibPart found = part;
    Int32 count = 0;
#if defined(ServerMainVers_2700)
    check(ACAPI_LibraryPart_GetNum(&count));
#else
    check(ACAPI_LibPart_GetNum(&count));
#endif
    for (Int32 i = 1; i <= count; ++i) {
        API_LibPart each = {};
        each.index = i;
#if defined(ServerMainVers_2700)
        err = ACAPI_LibraryPart_Get(&each);
#else
        err = ACAPI_LibPart_Get(&each);
#endif
        delete each.location;
        each.location = nullptr;
        // The name first: it spares looking up the ancestors of every other part.
        if (err == NoError && each.isPlaceable && !each.missingDef && GS::UniString(each.docu_UName) == wanted &&
            kindOf(each, known) == type) {
            part = each;
            return true;
        }
    }
    part = found;
    return searched;
}
} // namespace arc
