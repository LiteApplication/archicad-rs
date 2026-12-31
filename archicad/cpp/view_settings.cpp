// Renovation filters, model view options and the current layer combination.
#include "cpp/view_settings.h"
#include "archicad/src/view_settings/bridge.rs.h"

namespace {
GS::Array<API_Guid> filterIds() {
    GS::Array<API_Guid> ids;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Renovation_GetRenovationFilters(&ids));
#else
    arc::check(ACAPI_Database(APIDb_GetRenovationFiltersID, &ids));
#endif
    return ids;
}

// Frees what Archicad allocates inside model view options, also when something fails.
struct GdlOptions {
    API_GDLModelViewOptions **options;
    ~GdlOptions() { ACAPI_FreeGDLModelViewOptionsPtr(options); }
};
} // namespace

rust::Vec<ArcViewFilter> arc_renovation_filters() {
    rust::Vec<ArcViewFilter> out;
    for (const API_Guid &id : filterIds()) {
        GS::UniString name;
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_Renovation_GetRenovationFilterName(&id, &name));
#else
        API_Guid guid = id;
        arc::check(ACAPI_Goodies(APIAny_GetRenovationFilterNameID, &guid, &name));
#endif
        ArcViewFilter item;
        item.id = arc::fromApi(id);
        item.name = arc::str(name);
        out.push_back(std::move(item));
    }
    return out;
}

ArcGuid arc_renovation_filter() {
    API_Guid id = APINULLGuid;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Renovation_GetActualRenovationFilter(&id));
#else
    arc::check(ACAPI_Database(APIDb_GetActualRenovationFilterID, &id));
#endif
    return arc::fromApi(id);
}

void arc_set_renovation_filter(const ArcGuid &id) {
    API_Guid guid = arc::toApi(id);
    if (!filterIds().Contains(guid))
        throw std::runtime_error("the project has no such renovation filter");
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Renovation_SetActualRenovationFilter(&guid));
#else
    arc::check(ACAPI_Database(APIDb_SetActualRenovationFilterID, &guid));
#endif
}

rust::Vec<ArcViewCombination> arc_model_view_combinations() {
    rust::Vec<ArcViewCombination> out;
#if defined(ServerMainVers_2700)
    UInt32 count = 0;
    ACAPI_Navigator_ModelViewOptions_GetNum(count);
    for (UInt32 i = 1; i <= count; ++i) {
        GS::UniString name;
        API_ModelViewOptionsType options = {};
        options.head.index = static_cast<Int32>(i);
        options.head.uniStringNamePtr = &name;
        const GSErrCode err = ACAPI_Navigator_ModelViewOptions_Get(&options);
        if (err == APIERR_DELETED || err == APIERR_BADINDEX)
            continue;
        arc::check(err);
        const GdlOptions owned{&options.modelViewOpt.gdlOptions};
        ArcViewCombination item;
        item.index = static_cast<std::int32_t>(i);
        item.name = arc::str(name);
        out.push_back(std::move(item));
    }
#else
    // Up to Archicad 26 the combinations are attributes; deleted ones leave holes.
    API_AttributeIndex last = 0;
    arc::check(ACAPI_Attribute_GetNum(API_ModelViewOptionsID, &last));
    for (API_AttributeIndex i = 1; i <= last; ++i) {
        GS::UniString name;
        API_Attribute attribute = {};
        attribute.header.typeID = API_ModelViewOptionsID;
        attribute.header.index = i;
        attribute.header.uniStringNamePtr = &name;
        const GSErrCode err = ACAPI_Attribute_Get(&attribute);
        if (err == APIERR_DELETED)
            continue;
        arc::check(err);
        const GdlOptions owned{&attribute.modelViewOpt.modelViewOpt.gdlOptions};
        ArcViewCombination item;
        item.index = static_cast<std::int32_t>(i);
        item.name = arc::str(name);
        out.push_back(std::move(item));
    }
#endif
    return out;
}

ArcViewOptions arc_view_options() {
    API_ViewOptions options = {};
    short combination = 0;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_GetViewOptions(&options, &combination));
#else
    arc::check(ACAPI_Environment(APIEnv_GetViewOptionsID, &options, &combination));
#endif
    const GdlOptions owned{&options.modelViewOpt.gdlOptions};
    ArcViewOptions out;
    out.combination = combination;
    out.zone_stamps_hidden = options.modelViewOpt.zoneHideZoneStamp;
    out.column_hidden_lines = options.modelViewOpt.coluHiddenlineUnderSlabs;
    out.beam_hidden_lines = options.modelViewOpt.beamHiddenlineUnderSlabs;
    out.bold_cut_lines = options.onScreenViewOpt.boldCutLines;
    out.drawing_frames = options.onScreenViewOpt.showDrawingFrames;
    out.master_items = options.onScreenViewOpt.showMasterItems;
    return out;
}

std::int32_t arc_current_layer_combination() {
#if defined(ServerMainVers_2700)
    API_AttributeIndex index = ACAPI_CreateAttributeIndex(0);
    arc::check(ACAPI_Navigator_GetCurrLayerComb(&index));
    return index.ToInt32_Deprecated();
#else
    API_AttributeIndex index = 0;
    arc::check(ACAPI_Environment(APIEnv_GetCurrLayerCombID, &index));
    return index;
#endif
}

void arc_set_current_layer_combination(std::int32_t number) {
#if defined(ServerMainVers_2700)
    API_AttributeIndex index = ACAPI_CreateAttributeIndex(number);
    arc::check(ACAPI_Navigator_ChangeCurrLayerComb(&index));
#else
    API_AttributeIndex index = static_cast<API_AttributeIndex>(number);
    arc::check(ACAPI_Environment(APIEnv_ChangeCurrLayerCombID, &index));
#endif
}
