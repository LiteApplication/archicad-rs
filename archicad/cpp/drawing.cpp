// DevKit functions that hand their results to a callback. The callbacks take no user data,
// so the list being filled is kept in a global for the duration of the call.
#include "cpp/drawing.h"
#include "archicad/src/drawing/bridge.rs.h"

namespace {
template <class T> struct Collector {
    static thread_local Collector *current;
    rust::Vec<T> items;
    bool failed = false;
    Collector *previous;
    Collector() : previous(current) { current = this; }
    ~Collector() { current = previous; }

    // Runs a callback body, keeping exceptions away from Archicad.
    template <class Body> static void add(Body &&body) noexcept {
        if (current == nullptr)
            return;
        try {
            body(current->items);
        } catch (...) {
            current->failed = true;
        }
    }

    rust::Vec<T> finish(GSErrCode err) {
        arc::check(err);
        if (failed)
            throw std::runtime_error("collecting the drawing failed");
        return std::move(items);
    }
};
template <class T> thread_local Collector<T> *Collector<T>::current = nullptr;

template <class Index> std::int32_t toInt(const Index &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return static_cast<std::int32_t>(index);
#endif
}

void push(rust::Vec<double> &out, std::initializer_list<double> values) {
    for (const double value : values)
        out.push_back(value);
}

// Archicad's coordinate and contour arrays leave element 0 unused.
void outline(rust::Vec<double> &coords, rust::Vec<double> &arcs, const API_Coord *from, Int32 nCoords,
             const API_PolyArc *curves, Int32 nArcs) {
    if (from != nullptr)
        for (Int32 i = 1; i <= nCoords; ++i)
            push(coords, {from[i].x, from[i].y});
    if (curves != nullptr)
        for (Int32 i = 0; i < nArcs; ++i)
            push(arcs, {static_cast<double>(curves[i].begIndex), static_cast<double>(curves[i].endIndex),
                        curves[i].arcAngle});
}

GSErrCode onPrimitive(const API_PrimElement *prim, const void *par1, const void *par2, const void *par3) {
    Collector<RawPrimitive>::add([&](rust::Vec<RawPrimitive> &items) {
        RawPrimitive out = {};
        out.pen = static_cast<std::int32_t>(prim->header.pen.penIndex);
        out.layer = toInt(prim->header.layer);
        switch (prim->header.typeID) {
        case API_PrimPointID:
            out.kind = 1;
            push(out.numbers, {prim->point.loc.x, prim->point.loc.y});
            break;
        case API_PrimLineID:
            out.kind = 2;
            push(out.numbers, {prim->line.c1.x, prim->line.c1.y, prim->line.c2.x, prim->line.c2.y});
            break;
        case API_PrimArcID: {
            const API_PrimArc &a = prim->arc;
            out.kind = 3;
            out.flag = a.whole;
            push(out.numbers, {a.orig.x, a.orig.y, a.r, a.begAng, a.endAng, a.angle, a.ratio});
            break;
        }
        case API_PrimTextID:
            out.kind = 4;
            push(out.numbers,
                 {prim->text.loc.x, prim->text.loc.y, prim->text.angle, prim->text.heightMM});
            if (par2 != nullptr)
                out.text = arc::str(GS::UniString(reinterpret_cast<const GS::UniChar::Layout *>(par2)));
            break;
        case API_PrimPLineID:
            out.kind = 5;
            outline(out.coords, out.arcs, static_cast<const API_Coord *>(par1), prim->pline.nCoords,
                    static_cast<const API_PolyArc *>(par3), prim->pline.nArcs);
            break;
        case API_PrimTriID:
            out.kind = 6;
            out.flag = prim->tri.solid;
            for (const API_Coord &c : prim->tri.c)
                push(out.numbers, {c.x, c.y});
            break;
        case API_PrimPolyID: {
            out.kind = 7;
            out.flag = prim->poly.solid;
            outline(out.coords, out.arcs, static_cast<const API_Coord *>(par1), prim->poly.nCoords,
                    static_cast<const API_PolyArc *>(par3), prim->poly.nArcs);
            const Int32 *ends = static_cast<const Int32 *>(par2);
            if (ends != nullptr)
                for (Int32 i = 1; i <= prim->poly.nSubPolys; ++i)
                    out.ends.push_back(ends[i]);
            break;
        }
        default: // pictures and the markers that bracket groups of primitives
            return;
        }
        items.push_back(std::move(out));
    });
    return NoError;
}

GSErrCode onGridLine(const API_NumberingGridLine *line) {
    Collector<RawGridLine>::add([&](rust::Vec<RawGridLine> &items) {
        items.push_back({line->begC.x, line->begC.y, line->endC.x, line->endC.y,
                         static_cast<std::int32_t>(line->penInd), toInt(line->ltypeInd)});
    });
    return NoError;
}

void onReduction(const API_RoomReductionPolyType *reduction) {
    Collector<RawReduction>::add([&](rust::Vec<RawReduction> &items) {
        RawReduction out = {};
        out.kind = reduction->type;
        out.percent = reduction->percent;
        out.area = reduction->area;
        outline(out.coords, out.arcs, reduction->coords ? *reduction->coords : nullptr, reduction->nCoords,
                reduction->arcs ? *reduction->arcs : nullptr, reduction->nArcs);
        if (reduction->subPolys != nullptr)
            for (Int32 i = 1; i <= reduction->nSubPolys; ++i)
                out.ends.push_back((*reduction->subPolys)[i]);
        items.push_back(std::move(out));
    });
    // The callback owns these.
    API_RoomReductionPolyType *owned = const_cast<API_RoomReductionPolyType *>(reduction);
    BMKillHandle(reinterpret_cast<GSHandle *>(&owned->coords));
    BMKillHandle(reinterpret_cast<GSHandle *>(&owned->subPolys));
    BMKillHandle(reinterpret_cast<GSHandle *>(&owned->arcs));
}
} // namespace

rust::Vec<RawPrimitive> arc_drawing_element(const ArcGuid &guid) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&head));
    Collector<RawPrimitive> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_DrawingPrimitive_ShapePrims(head, onPrimitive));
#else
    return out.finish(ACAPI_Element_ShapePrims(head, onPrimitive));
#endif
}

rust::Vec<RawPrimitive> arc_drawing_element_with(const ArcGuid &guid, bool dontClip, bool allStories) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&head));
    API_ShapePrimsParams params = {};
    params.dontClip = dontClip;
    params.allStories = allStories;
    Collector<RawPrimitive> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_DrawingPrimitive_ShapePrimsExt(head, onPrimitive, &params));
#else
    return out.finish(ACAPI_Element_ShapePrimsExt(head, onPrimitive, &params));
#endif
}

rust::Vec<RawPrimitive> arc_drawing_library_part(std::int32_t index, const ArcGuid &instance) {
    const API_Guid guid = arc::toApi(instance);
    Collector<RawPrimitive> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_LibraryPart_ShapePrims(index, guid, APIGdl_Default, onPrimitive));
#else
    return out.finish(ACAPI_LibPart_ShapePrims(index, guid, APIGdl_Default, onPrimitive));
#endif
}

rust::Vec<RawPrimitive> arc_drawing_story_levels() {
    API_DatabaseInfo database = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_GetCurrentDatabase(&database));
#else
    arc::check(ACAPI_Database(APIDb_GetCurrentDatabaseID, &database));
#endif
    Collector<RawPrimitive> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_DrawingPrimitive_DrawStoryControl(&database.databaseUnId, onPrimitive));
#else
    return out.finish(ACAPI_Database(APIDb_DrawStoryControlID, &database.databaseUnId,
                                     reinterpret_cast<void *>(onPrimitive)));
#endif
}

rust::Vec<RawGridLine> arc_drawing_grid_lines() {
    Collector<RawGridLine> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_Drawing_GetNumberingGridLines(onGridLine));
#else
    return out.finish(ACAPI_Environment(APIEnv_GetNumberingGridLinesID, reinterpret_cast<void *>(onGridLine)));
#endif
}

rust::Vec<RawReduction> arc_drawing_room_reductions(const ArcGuid &zone) {
    const API_Guid guid = arc::toApi(zone);
    Collector<RawReduction> out;
#if defined(ServerMainVers_2700)
    return out.finish(ACAPI_Element_RoomReductions(&guid, onReduction));
#else
    API_Guid copy = guid;
    return out.finish(
        ACAPI_Database(APIDb_RoomReductionsID, &copy, reinterpret_cast<void *>(onReduction)));
#endif
}
