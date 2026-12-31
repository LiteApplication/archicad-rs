// Entry points Archicad calls, plus the few helpers that are not worth generating.
#include "cpp/shim.h"
#include "cpp/addons.h"
#include "cpp/documentation.h"
#include "cpp/integration.h"
#include "archicad/src/native.rs.h"

#include "CH.hpp"
#include "DGModule.hpp"
#include "RS.hpp"

#include <algorithm>
#include <cmath>
#include <string>
#include <vector>

namespace {
constexpr short kInfoStrings = 32000;
constexpr short kMenuStrings = 32500;

GSErrCode onMenu(const API_MenuParams *params) {
    if (params->menuItemRef.menuResID == kMenuStrings)
        arc_on_menu(params->menuItemRef.itemIndex);
    return NoError;
}
// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

// A new element starts from the current settings of its tool.
void toolDefaults(API_Element &element, API_ElemTypeID type, API_ElementMemo *memo) {
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(type);
#else
    element.header.typeID = type;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, memo));
}

// NaN means: keep what the tool is set to.
void set(double &field, double value) {
    if (!std::isnan(value))
        field = value;
}

// Archicad creates elements on stories that do not exist.
void requireStory(short index) {
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    if (info.data != nullptr)
        BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    if (index < info.firstStory || index > info.lastStory)
        throw std::runtime_error("there is no story with that index");
}

ArcGuid create(API_Element &element, API_ElementMemo *memo, double story) {
    if (!std::isnan(story)) {
        element.header.floorInd = static_cast<short>(story);
        requireStory(element.header.floorInd);
    }
    arc::check(ACAPI_Element_Create(&element, memo));
    return arc::fromApi(element.header.guid);
}

// Finds a library part by name and puts its parameters in `memo`.
std::int32_t useLibraryPart(API_LibTypeID type, rust::Str name, API_ElementMemo &memo, double &width,
                            double &depth) {
    API_LibPart part = {};
    if (!arc::findLibPart(part, type, name))
        throw std::runtime_error("no library part named \"" + std::string(name.data(), name.size()) + "\"");

    Int32 count = 0;
    API_AddParType **params = nullptr;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_LibraryPart_GetParams(part.index, &width, &depth, &count, &params));
#else
    arc::check(ACAPI_LibPart_GetParams(part.index, &width, &depth, &count, &params));
#endif
    ACAPI_DisposeAddParHdl(&memo.params);
    memo.params = params;
    return part.index;
}

template <typename Handle> void drop(Handle &handle) {
    BMKillHandle(reinterpret_cast<GSHandle *>(&handle));
}

// An empty handle of `count` items.
template <typename T> T **allocate(std::size_t count) {
    T **handle = reinterpret_cast<T **>(BMAllocateHandle(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (handle == nullptr)
        throw std::runtime_error("out of memory");
    return handle;
}

// Fills the memo's handles with contours as Archicad stores them: coordinates from index 1, the
// last index of each contour in `pends`. Rust has closed and oriented them already.
API_Polygon path(rust::Slice<const double> xy, rust::Slice<const std::int32_t> ends,
                 rust::Slice<const double> arcs, API_Coord **&coords, Int32 **&pends, API_PolyArc **&parcs) {
    API_Polygon polygon = {};
    polygon.nCoords = static_cast<Int32>(xy.size() / 2);
    polygon.nSubPolys = static_cast<Int32>(ends.size());
    polygon.nArcs = static_cast<Int32>(arcs.size() / 3);
    drop(coords);
    drop(pends);
    drop(parcs);
    coords = allocate<API_Coord>(polygon.nCoords + 1);
    pends = allocate<Int32>(polygon.nSubPolys + 1);
    for (Int32 i = 0; i < polygon.nCoords; ++i)
        (*coords)[i + 1] = {xy[2 * i], xy[2 * i + 1]};
    for (Int32 i = 0; i < polygon.nSubPolys; ++i)
        (*pends)[i + 1] = ends[i];
    if (polygon.nArcs > 0) {
        parcs = allocate<API_PolyArc>(polygon.nArcs);
        for (Int32 i = 0; i < polygon.nArcs; ++i) {
            (*parcs)[i].begIndex = static_cast<Int32>(arcs[3 * i]);
            (*parcs)[i].endIndex = static_cast<Int32>(arcs[3 * i + 1]);
            (*parcs)[i].arcAngle = arcs[3 * i + 2];
        }
    }
    return polygon;
}

// Frees a memo array held by pointer.
template <typename T> void dropArray(T *&array) {
    if (array != nullptr)
        BMKillPtr(reinterpret_cast<GSPtr *>(&array));
}

template <typename T> T *allocateArray(std::size_t count) {
    T *array = reinterpret_cast<T *>(BMAllocatePtr(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (array == nullptr)
        throw std::runtime_error("out of memory");
    return array;
}

// Replaces the columns (or rows) of a curtain wall's grid by ones of the given sizes.
void gridSizes(API_CWSegmentPatternData &pattern, rust::Slice<const double> sizes) {
    const UInt32 count = static_cast<UInt32>(sizes.size());
    dropArray(pattern.pattern);
    dropArray(pattern.flexibleIDs);
    pattern.pattern = allocateArray<double>(count);
    pattern.flexibleIDs = allocateArray<UInt32>(count);
    for (UInt32 i = 0; i < count; ++i) {
        pattern.pattern[i] = sizes[i];
        pattern.flexibleIDs[i] = i;
    }
    pattern.logic = APICWSePL_FixedSizes;
    pattern.nPattern = count;
    pattern.nFlexibleIDs = count;
    pattern.nDivisions = 1;
    pattern.endWithID = count - 1;
}

// The cells hold the panels and frames of the grid, row by row from the bottom. A grid of
// another size repeats the tool's cells.
void curtainWallGrid(API_ElementMemo &memo, rust::Slice<const double> columns, rust::Slice<const double> rows) {
    if (columns.empty() && rows.empty())
        return;
    const UInt32 oldColumns = memo.cWSegPrimaryPattern.nPattern;
    const UInt32 oldRows = memo.cWSegSecondaryPattern.nPattern;
    if (memo.cWSegPatternCells == nullptr || oldColumns == 0 || oldRows == 0)
        throw std::runtime_error("the Curtain Wall tool has no grid pattern to change");
    if (!columns.empty())
        gridSizes(memo.cWSegPrimaryPattern, columns);
    if (!rows.empty())
        gridSizes(memo.cWSegSecondaryPattern, rows);
    const UInt32 newColumns = memo.cWSegPrimaryPattern.nPattern;
    const UInt32 newRows = memo.cWSegSecondaryPattern.nPattern;
    API_CWSegmentPatternCellData *cells = allocateArray<API_CWSegmentPatternCellData>(newColumns * newRows);
    for (UInt32 row = 0; row < newRows; ++row)
        for (UInt32 column = 0; column < newColumns; ++column)
            cells[row * newColumns + column] =
                memo.cWSegPatternCells[(row % oldRows) * oldColumns + column % oldColumns];
    dropArray(memo.cWSegPatternCells);
    memo.cWSegPatternCells = cells;
}

UInt32 panelTypeCount(const API_ElementMemo &memo) {
    if (memo.cWallPanelDefaults == nullptr)
        return 0;
    return static_cast<UInt32>(BMpGetSize(reinterpret_cast<GSPtr>(memo.cWallPanelDefaults)) / sizeof(API_CWPanelType));
}

// What a grid cell calls the panel type using the library part of this name, adding one to the
// curtain wall if there is none.
UInt32 libraryPartPanelClass(API_Element &element, API_ElementMemo &memo, rust::Str name) {
    API_LibPart part = {};
    if (!arc::findLibPart(part, APILib_ObjectID, name))
        throw std::runtime_error("no library part named \"" + std::string(name.data(), name.size()) + "\"");

    const UInt32 count = panelTypeCount(memo);
    for (UInt32 i = 0; i < count; ++i)
        if (memo.cWallPanelDefaults[i].hasSymbol && memo.cWallPanelDefaults[i].libInd == part.index)
            return APICWPanelClass_FirstCustomClass + i;
    if (count == 0)
        throw std::runtime_error("the Curtain Wall tool has no panel type to copy");

    API_CWPanelType *classes = allocateArray<API_CWPanelType>(count + 1);
    std::copy(memo.cWallPanelDefaults, memo.cWallPanelDefaults + count, classes);
    API_CWPanelType &added = classes[count];
    added = classes[0];
    added.objectType = APICWPaObjectType_GDL;
    added.hasSymbol = true;
    added.libInd = part.index;
    // "{main}-{revision}": the symbol is known by its main part.
    added.symbolID = APIGuidFromString(std::string(part.ownUnID).substr(1, 36).c_str());
    added.deleteFlag = false;
    added.defaultSubElem = false;
    std::fill(std::begin(added.className), std::end(added.className), GS::uchar_t(0));
    GS::ucsncpy(added.className, arc::uni(name).ToUStr().Get(),
                sizeof(added.className) / sizeof(added.className[0]) - 1);
    dropArray(memo.cWallPanelDefaults);
    memo.cWallPanelDefaults = classes;
    element.curtainWall.nPanelDefaults = count + 1;
    return APICWPanelClass_FirstCustomClass + count;
}

// What a grid cell calls the tool's panel type of this name; no name means no panel.
UInt32 panelClass(const API_ElementMemo &memo, rust::Str name) {
    if (name.empty())
        return APICWPanelClass_Deleted;
    const GS::UniString wanted = arc::uni(name);
    for (UInt32 i = 0; i < panelTypeCount(memo); ++i)
        if (GS::UniString(memo.cWallPanelDefaults[i].className) == wanted)
            return APICWPanelClass_FirstCustomClass + i;
    throw std::runtime_error("the Curtain Wall tool has no panel type named \"" +
                             std::string(name.data(), name.size()) + "\"");
}

// Sets the panels of the grid's cells; the given rows, and the panels of each, repeat.
void curtainWallPanels(API_Element &element, API_ElementMemo &memo, rust::Slice<const rust::Str> panels,
                       rust::Slice<const std::uint8_t> parts, rust::Slice<const std::int32_t> ends) {
    if (ends.empty())
        return;
    const UInt32 columns = memo.cWSegPrimaryPattern.nPattern;
    const UInt32 rows = memo.cWSegSecondaryPattern.nPattern;
    if (memo.cWSegPatternCells == nullptr || columns == 0 || rows == 0)
        throw std::runtime_error("the Curtain Wall tool has no grid pattern to change");
    std::vector<UInt32> classes;
    for (std::size_t i = 0; i < panels.size(); ++i)
        classes.push_back(parts[i] != 0 ? libraryPartPanelClass(element, memo, panels[i])
                                        : panelClass(memo, panels[i]));
    for (UInt32 row = 0; row < rows; ++row) {
        const std::size_t given = row % ends.size();
        const std::size_t begin = given == 0 ? 0 : ends[given - 1];
        const std::size_t count = ends[given] - begin;
        for (UInt32 column = 0; column < columns; ++column) {
            API_CWSegmentPatternCellData &cell = memo.cWSegPatternCells[row * columns + column];
            cell.leftPanelID = cell.rightPanelID = classes[begin + column % count];
        }
    }
}

// Sets how the stair turns at the points of its baseline and which edges are landings.
// Both arrays go by point like the coordinates, from index 1; empty leaves them to Archicad.
void stairTurns(API_StairPolylineData &line, rust::Slice<const std::int32_t> turns,
                rust::Slice<const std::int32_t> segments) {
    dropArray(line.edgeData);
    dropArray(line.vertexData);
    if (turns.empty())
        return;
    const std::size_t count = static_cast<std::size_t>(line.polygon.nCoords) + 1;
    const std::size_t points = turns.size() / 4; // four numbers each
    if (points >= count || segments.size() >= count)
        throw std::runtime_error("more stair turns than baseline points");
    line.edgeData = allocateArray<API_StairPolylineEdgeData>(count);
    line.vertexData = allocateArray<API_StairPolylineVertexData>(count);
    for (std::size_t i = 0; i < segments.size(); ++i)
        line.edgeData[i + 1].segmentType = static_cast<API_StairSegmentTypeID>(segments[i]);
    for (std::size_t i = 0; i < points; ++i) {
        API_StairPolylineVertexData &vertex = line.vertexData[i + 1];
        vertex.turnType = static_cast<API_StairTurnTypeID>(turns[4 * i]);
        vertex.winderType = static_cast<API_StairWinderID>(turns[4 * i + 1]);
        const std::int32_t first = turns[4 * i + 2], second = turns[4 * i + 3];
        const bool winders = vertex.turnType == APIST_WinderTurn && first > 0;
        const bool divided = vertex.turnType == APIST_DividedLandingTurn && first > 0;
        // Winders cannot be laid out with these left at zero.
        vertex.winderStepNumBackward = winders ? first : 1;
        vertex.winderStepNumForward = winders ? second : 1;
        vertex.innerWidthOffsetType = APIIWO_Min;
        vertex.numOfWindersType = winders ? APIWN_Fix : APIWN_Min;
        vertex.dividedLandingNumOfWindersType = divided ? APIDWN_Fix : APIDWN_Optimal;
        vertex.dividedLandingFixedNumOfSteps = divided ? first : 2;
    }
}

// Archicad lays a stair's steps out from its rules, not from the sizes in the element, so a
// size asked for has to be the only one the rules allow. The rules combining riser and going
// would win over it.
void releaseCombinedRules(API_StairRulesData &rules) {
    rules.ruleMinApplied = rules.ruleMaxApplied = false;
    rules.riserPlusGoingMinApplied = rules.riserPlusGoingMaxApplied = false;
    rules.riserGoingRatioMinApplied = rules.riserGoingRatioMaxApplied = false;
    rules.stairPitchMinApplied = rules.stairPitchMaxApplied = false;
}

void pinTread(API_StairType &stair, double depth) {
    stair.treadDepth = depth;
    stair.treadDepthLocked = true;
    stair.rules.treadDepthMinValue = stair.rules.treadDepthMaxValue = depth;
    stair.rules.treadDepthMinApplied = stair.rules.treadDepthMaxApplied = true;
    releaseCombinedRules(stair.rules);
}

// Keeps a stair's height, number of risers and riser height in agreement. NaN and 0 steps
// mean: not asked for. Returns the number of risers the stair should get, 0 for any.
UInt32 risers(API_StairType &stair, double height, std::int32_t steps, double riserHeight) {
    const bool hasRiser = !std::isnan(riserHeight);
    if (std::isnan(height) && steps > 0 && hasRiser)
        height = steps * riserHeight;
    if (!std::isnan(height)) {
        stair.totalHeight = height;
        stair.totalHeightLocked = true;
        stair.relativeTopStory = 0; // or the top story would decide the height
    }
    if (steps == 0 && !hasRiser)
        return 0;
    UInt32 count = static_cast<UInt32>(steps);
    if (count == 0)
        count = static_cast<UInt32>((std::max)(1L, std::lround(stair.totalHeight / riserHeight)));
    stair.stepNum = count;
    stair.riserHeight = stair.totalHeight / count;
    // A little room, for the rounding of the division.
    stair.rules.riserHeightMinValue = stair.riserHeight - 1e-4;
    stair.rules.riserHeightMaxValue = stair.riserHeight + 1e-4;
    stair.rules.riserHeightMinApplied = stair.rules.riserHeightMaxApplied = true;
    releaseCombinedRules(stair.rules);
    return count;
}

// The elevation above the project zero of a story (NaN: the active one), which is returned in
// `target`.
double storyElevation(double story, short &target, short &active) {
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    active = info.actStory;
    target = std::isnan(story) ? active : static_cast<short>(story);
    const bool exists = target >= info.firstStory && target <= info.lastStory;
    const double elevation = exists ? (*info.data)[target - info.firstStory].level : 0;
    BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    if (!exists)
        throw std::runtime_error("no story " + std::to_string(target));
    return elevation;
}

// Replaces the content of a text or text label.
void setText(API_TextType &text, API_ElementMemo &memo, rust::Str content) {
    text.nonBreaking = true; // no wrapping width to choose
    text.multiStyle = false;
    text.useEolPos = false;
    // The paragraphs of the default text would cut the new one short.
    ACAPI_DisposeParagraphsHdl(&memo.paragraphs);
    const GS::UniString string = arc::uni(content);
#if defined(ServerMainVers_2800)
    delete memo.textContent;
    memo.textContent = new GS::UniString(string);
#else
    text.charCode = CC_UniCode;
    drop(memo.textContent);
    memo.textContent = BMhAllClear((string.GetLength() + 1) * sizeof(GS::uchar_t));
    if (memo.textContent == nullptr)
        throw std::runtime_error("out of memory");
    GS::ucscpy(reinterpret_cast<GS::uchar_t *>(*memo.textContent), string.ToUStr().Get());
#endif
}

// A text label is drawn from its paragraphs: one for each line, in the style of the tool.
void setParagraphs(const API_TextType &text, API_ElementMemo &memo, rust::Str content) {
    const std::size_t lines = std::count(content.begin(), content.end(), '\n') + 1;
    memo.paragraphs = allocate<API_ParagraphType>(lines);
    const char *start = content.begin();
    Int32 from = 0;
    for (std::size_t i = 0; i < lines; ++i) {
        const char *end = std::find(start, content.end(), '\n');
        const auto length = static_cast<Int32>(arc::uni(rust::Str(start, end - start)).GetLength());
        API_ParagraphType &paragraph = (*memo.paragraphs)[i];
        paragraph.from = from;
        paragraph.range = length;
        paragraph.just = text.just;
        paragraph.spacing = text.spacing;
        paragraph.run = reinterpret_cast<API_RunType *>(BMAllocatePtr(sizeof(API_RunType), ALLOCATE_CLEAR, 0));
        if (paragraph.run == nullptr)
            throw std::runtime_error("out of memory");
        paragraph.run[0].range = length;
        paragraph.run[0].pen = text.pen;
        paragraph.run[0].faceBits = text.faceBits;
        paragraph.run[0].font = text.font;
        paragraph.run[0].effectBits = static_cast<unsigned short>(text.effectsBits);
        paragraph.run[0].size = text.size;
        from += length + 1; // the line break
        start = end + 1;
    }
}

// A window or door comes with its marker, which has a memo of its own.
struct MarkerElement {
    API_SubElement data = {};
    ~MarkerElement() { ACAPI_DisposeElemMemoHdls(&data.memo); }
};

// Best effort: without it the marker keeps what GetDefaultsExt gave.
void markerParameters(API_Element &element, API_ElementMemo &memo) {
    API_LibPart part = {};
#if defined(ServerMainVers_2700)
    GSErrCode err = ACAPI_LibraryPart_GetMarkerParent(element.header.type, part);
    if (err == NoError)
        err = ACAPI_LibraryPart_Search(&part, false, true);
#elif defined(ServerMainVers_2600)
    GSErrCode err = ACAPI_Goodies_GetMarkerParent(element.header.type, part);
    if (err == NoError)
        err = ACAPI_LibPart_Search(&part, false, true);
#else
    GSErrCode err = ACAPI_Goodies(APIAny_GetMarkerParentID, &element.header.typeID, &part);
    if (err == NoError)
        err = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    if (err != NoError)
        return;
    double width = 0, depth = 0;
    Int32 count = 0;
    API_AddParType **params = nullptr;
#if defined(ServerMainVers_2700)
    err = ACAPI_LibraryPart_GetParams(part.index, &width, &depth, &count, &params);
#else
    err = ACAPI_LibPart_GetParams(part.index, &width, &depth, &count, &params);
#endif
    if (err == NoError) {
        ACAPI_DisposeAddParHdl(&memo.params);
        memo.params = params;
    }
}

// The tool's note and witness line settings, for one point of a dimension.
void dimensionPoint(API_DimElem &item, const API_DimensionType &dimension) {
    item.note = dimension.defNote;
    item.note.contentUStr = nullptr; // each would be freed with the memo
    item.witnessVal = dimension.defWitnessVal;
    item.witnessForm = dimension.defWitnessForm;
#if defined(ServerMainVers_3000)
    item.witnessExtensionLinePen = dimension.defWitnessExtensionLinePen;
    item.witnessExtensionLineType = dimension.defWitnessExtensionLineType;
    item.witnessExtensionGap = dimension.defWitnessExtensionGap;
    item.witnessExtensionGapSize = dimension.defWitnessExtensionGapSize;
    item.witnessOverrideExtension = dimension.defWitnessOverrideExtension;
#endif
}

// Archicad wants every shell profile closed. Each edge makes a surface, except the one added
// here to close an open profile.
API_Polygon shellProfile(rust::Slice<const double> points, rust::Slice<const double> arcs,
                         API_ShellShapeData &profile) {
    const std::size_t size = points.size();
    const bool open = std::fabs(points[0] - points[size - 2]) > 1e-6 || std::fabs(points[1] - points[size - 1]) > 1e-6;
    std::vector<double> xy(points.begin(), points.end());
    if (open) {
        xy.push_back(points[0]);
        xy.push_back(points[1]);
    }
    const std::int32_t end = static_cast<std::int32_t>(xy.size() / 2);
    const API_Polygon polygon = path({xy.data(), xy.size()}, {&end, 1}, arcs, profile.coords, profile.pends,
                                     profile.parcs);
    drop(profile.bodyFlags);
    profile.bodyFlags = allocate<bool>(polygon.nCoords + 1);
    for (Int32 i = 1; i <= polygon.nCoords; ++i)
        (*profile.bodyFlags)[i] = true;
    if (open)
        (*profile.bodyFlags)[polygon.nCoords - 1] = false;
    return polygon;
}

// Rows of x, y, z; the columns are the local axes and the origin in the parent's coordinates.
void frame(API_Tranmat &matrix, const API_Vector3D &x, const API_Vector3D &y, const API_Vector3D &z,
           const API_Coord3D &origin) {
    const double values[12] = {x.x, y.x, z.x, origin.x, x.y, y.y, z.y, origin.y, x.z, y.z, z.z, origin.z};
    std::copy(values, values + 12, matrix.tmx);
}

API_Elem_Head headerOf(const ArcGuid &guid) {
    API_Elem_Head header = {};
    header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&header));
    return header;
}
} // namespace

API_AddonType CheckEnvironment(API_EnvirParams *envir) {
    RSGetIndString(&envir->addOnInfo.name, kInfoStrings, 1, ACAPI_GetOwnResModule());
    RSGetIndString(&envir->addOnInfo.description, kInfoStrings, 2, ACAPI_GetOwnResModule());
    return arc_preload() ? APIAddon_Preload : APIAddon_Normal;
}

GSErrCode RegisterInterface(void) {
    arc_addons_register();
    GSErrCode err = arc_integration_register();
    if (err == NoError)
        err = arc_publishing_register();
    if (err != NoError || arc_menu_len() == 0)
        return err;
#if defined(ServerMainVers_2700)
    return ACAPI_MenuItem_RegisterMenu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#else
    return ACAPI_Register_Menu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#endif
}

GSErrCode Initialize(void) {
    GSErrCode err = NoError;
    if (arc_menu_len() != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_MenuItem_InstallMenuHandler(kMenuStrings, onMenu);
#else
        err = ACAPI_Install_MenuHandler(kMenuStrings, onMenu);
#endif
    if (err == NoError)
        err = arc_integration_install();
    if (err == NoError)
        err = arc_publishing_install();
    if (err == NoError)
        arc_addons_install();
    if (err == NoError)
        arc_on_load();
    return err;
}

GSErrCode FreeData(void) {
    arc_on_unload();
    arc_integration_free();
    arc_publishing_free();
    return NoError;
}

void arc_alert(rust::Str title, rust::Str text) {
    DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), "OK");
}

std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third) {
    return DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), arc::uni(first),
                   arc::uni(second), arc::uni(third));
}

ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story) {
    API_Element element = {};
    toolDefaults(element, API_WallID, nullptr);
    element.wall.begC = {x1, y1};
    element.wall.endC = {x2, y2};
    if (!std::isnan(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
    }
    set(element.wall.thickness, thickness);
    return create(element, nullptr, story);
}

ArcGuid arc_create_column(double x, double y, double height, double angle, double story) {
    API_Element element = {};
    Memo memo; // a column is made of segments, which hold its cross section
    toolDefaults(element, API_ColumnID, &memo.data);
    element.column.origoPos = {x, y};
    if (!std::isnan(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
    }
    set(element.column.axisRotationAngle, angle);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_ObjectID, &memo.data);
    if (!name.empty()) {
        double partWidth = 0, partDepth = 0;
        element.object.libInd = useLibraryPart(APILib_ObjectID, name, memo.data, partWidth, partDepth);
        element.object.xRatio = partWidth;
        element.object.yRatio = partDepth;
    }
    element.object.pos = {x, y};
    set(element.object.angle, angle);
    set(element.object.xRatio, width);
    set(element.object.yRatio, depth);
    set(element.object.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_slab(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double thickness, double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_SlabID, nullptr);
    element.slab.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    set(element.slab.thickness, thickness);
    set(element.slab.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_beam(double x1, double y1, double x2, double y2, double level, double story) {
    API_Element element = {};
    Memo memo; // the tool's cross section is in here
    toolDefaults(element, API_BeamID, &memo.data);
    element.beam.begC = {x1, y1};
    element.beam.endC = {x2, y2};
    set(element.beam.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double slope, double overhang, double level, double thickness, double story) {
    API_Element element = {};
    Memo memo;
    element.roof.roofClass = API_PolyRoofID;
    toolDefaults(element, API_RoofID, nullptr);
    API_PolyRoofData &roof = element.roof.u.polyRoof;
    roof.pivotPolygon = path(points, ends, arcs, memo.data.additionalPolyCoords, memo.data.additionalPolyPends,
                             memo.data.additionalPolyParcs);
    if (!std::isnan(slope)) {
        roof.levelNum = 1;
        roof.levelData[0].levelAngle = slope;
    }
    if (!std::isnan(overhang)) {
        roof.overHangType = API_OffsetOverhang; // the contour follows from the pivot polygon
        roof.eavesOverHang = overhang;
    }
    set(element.roof.shellBase.level, level);
    set(element.roof.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_zone(double x, double y, rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        rust::Str name, rust::Str number, double height, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_ZoneID, &memo.data);
    element.zone.manual = !points.empty();
    element.zone.pos = {x, y};
    if (points.empty())
        element.zone.refPos = {x, y};
    else
        element.zone.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    if (!name.empty()) {
        GS::ucsncpy(element.zone.roomName, arc::uni(name).ToUStr().Get(), API_UniLongNameLen - 1);
        element.zone.roomName[API_UniLongNameLen - 1] = 0;
    }
    if (!number.empty()) {
        GS::ucsncpy(element.zone.roomNoStr, arc::uni(number).ToUStr().Get(), 31);
        element.zone.roomNoStr[31] = 0;
    }
    if (!std::isnan(height)) {
        element.zone.roomHeight = height;
        element.zone.relativeTopStory = 0;
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_line(double x1, double y1, double x2, double y2, double story) {
    API_Element element = {};
    toolDefaults(element, API_LineID, nullptr);
    element.line.begC = {x1, y1};
    element.line.endC = {x2, y2};
    return create(element, nullptr, story);
}

ArcGuid arc_create_polyline(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                            double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_PolyLineID, nullptr);
    element.polyLine.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_arc(bool circle, double x, double y, double radius, double begin, double end, double story) {
    API_Element element = {};
    toolDefaults(element, circle ? API_CircleID : API_ArcID, nullptr);
    element.arc.origC = {x, y};
    element.arc.r = radius;
    element.arc.angle = 0;
    element.arc.ratio = 1;
    if (!circle) {
        element.arc.begAng = begin;
        element.arc.endAng = end;
    }
    return create(element, nullptr, story);
}

ArcGuid arc_create_fill(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_HatchID, nullptr);
    element.hatch.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_text(double x, double y, rust::Str content, double size, double angle, double story) {
    if (content.empty())
        throw std::runtime_error("a text cannot be empty");
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_TextID, nullptr);
    element.text.loc = {x, y};
    set(element.text.size, size);
    set(element.text.angle, angle);
    setText(element.text, memo.data, content);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_opening(bool door, const ArcGuid &wall, rust::Str name, double position, double width,
                           double height, double sill) {
    API_Element owner = {};
    owner.header.guid = arc::toApi(wall);
    arc::check(ACAPI_Element_Get(&owner));
#if defined(ServerMainVers_2600)
    const bool isWall = owner.header.type.typeID == API_WallID;
#else
    const bool isWall = owner.header.typeID == API_WallID;
#endif
    if (!isWall)
        throw std::runtime_error("windows and doors can only be created in a wall");
    if (owner.wall.type == APIWtyp_Poly)
        throw std::runtime_error("Archicad cannot put openings into polygonal walls");

    API_Element element = {};
    Memo memo;
    MarkerElement marker;
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(door ? API_DoorID : API_WindowID);
#else
    element.header.typeID = door ? API_DoorID : API_WindowID;
#endif
    marker.data.subType = APISubElement_MainMarker;
    arc::check(ACAPI_Element_GetDefaultsExt(&element, &memo.data, 1UL, &marker.data));
    markerParameters(element, marker.data.memo);

    // Doors share the layout of windows.
    API_OpeningBaseType &opening = element.window.openingBase;
    if (!name.empty()) {
        double partWidth = 0, partHeight = 0;
        opening.libInd = useLibraryPart(door ? APILib_DoorID : APILib_WindowID, name, memo.data, partWidth, partHeight);
        opening.width = partWidth;
        opening.height = partHeight;
    }
    set(opening.width, width);
    set(opening.height, height);
    set(element.window.lower, sill);
    element.window.objLoc = position;
    element.window.owner = owner.header.guid;
    arc::check(ACAPI_Element_CreateExt(&element, &memo.data, 1UL, &marker.data));
    return arc::fromApi(element.header.guid);
}

ArcGuid arc_create_mesh(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs, rust::Slice<const double> heights, double level,
                        double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_MeshID, nullptr);
    element.mesh.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    drop(memo.data.meshPolyZ);
    memo.data.meshPolyZ = allocate<double>(heights.size() + 1);
    for (std::size_t i = 0; i < heights.size(); ++i)
        (*memo.data.meshPolyZ)[i + 1] = heights[i];
    set(element.mesh.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_shell(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                         double x1, double y1, double x2, double y2, double level, double thickness, double story) {
    if (x1 == x2 && y1 == y2)
        throw std::runtime_error("a shell needs two different points to be extruded between");
    API_Element element = {};
    Memo memo;
    element.shell.shellClass = API_ExtrudedShellID;
    toolDefaults(element, API_ShellID, nullptr);
    API_ExtrudedShellData &shell = element.shell.u.extrudedShell;
    API_ShellShapeData &profile = memo.data.shellShapes[0];
    shell.shellShape = shellProfile(points, arcs, profile);
    shell.begC.x = x1;
    shell.begC.y = y1;
    shell.extrusionVector.x = x2 - x1;
    shell.extrusionVector.y = y2 - y1;
    shell.extrusionVector.z = 0.0;
    set(element.shell.shellBase.level, level);
    set(element.shell.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_skylight(const ArcGuid &roof, rust::Str name, double x, double y, double level, double width,
                            double height) {
    const API_Elem_Head owner = headerOf(roof);
#if defined(ServerMainVers_2600)
    const API_ElemTypeID ownerType = owner.type.typeID;
#else
    const API_ElemTypeID ownerType = owner.typeID;
#endif
    if (ownerType != API_RoofID && ownerType != API_ShellID)
        throw std::runtime_error("skylights can only be created in a roof or a shell");

    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_SkylightID, &memo.data);
    API_OpeningBaseType &opening = element.skylight.openingBase;
    if (!name.empty()) {
        double partWidth = 0, partHeight = 0;
        opening.libInd = useLibraryPart(APILib_SkylightID, name, memo.data, partWidth, partHeight);
        opening.width = partWidth;
        opening.height = partHeight;
    }
    set(opening.width, width);
    set(opening.height, height);
    element.skylight.owner = owner.guid;
    element.skylight.anchorPosition = {x, y};
    set(element.skylight.anchorLevel, level);
    return create(element, &memo.data, std::nan(""));
}

ArcGuid arc_create_label(double x, double y, double midX, double midY, double endX, double endY,
                         bool defaultPosition, rust::Str content, bool attached, const ArcGuid &parent, double story) {
    API_Element element = {};
    Memo memo;
    API_Guid owner = APINULLGuid;
    if (attached) {
        const API_Elem_Head header = headerOf(parent);
        owner = header.guid;
        // The tool keeps separate settings for each type of labelled element.
#if defined(ServerMainVers_2600)
        element.label.parentType = header.type;
#else
        element.label.parentType = header.typeID;
#endif
    }
    toolDefaults(element, API_LabelID, &memo.data);
    element.label.parent = owner;
    element.label.begC = {x, y};
    element.label.midC = {midX, midY};
    element.label.endC = {endX, endY};
    element.label.createAtDefaultPosition = defaultPosition;
    if (element.label.labelClass == APILblClass_Text) {
        if (!content.empty()) {
            setText(element.label.u.text, memo.data, content);
            setParagraphs(element.label.u.text, memo.data, content);
        }
        element.label.u.text.nonBreaking = true;
    } else if (!content.empty()) {
        throw std::runtime_error("set the Label tool to a text label to give a label its text");
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_dimension(rust::Slice<const double> points, double x, double y, double dx, double dy,
                             double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_DimensionID, &memo.data);
    API_DimensionType &dimension = element.dimension;
    const std::size_t count = points.size() / 4;
    dimension.defStaticDim = true;
    dimension.nDimElem = static_cast<Int32>(count);
    dimension.refC = {x, y};
    dimension.direction.x = dx;
    dimension.direction.y = dy;
    drop(memo.data.dimElems);
    memo.data.dimElems = allocate<API_DimElem>(count);
    for (std::size_t i = 0; i < count; ++i) {
        API_DimElem &item = (*memo.data.dimElems)[i];
        item.base.loc = {points[4 * i], points[4 * i + 1]};
        dimensionPoint(item, dimension);
        item.fixedPos = true;
        item.pos = {points[4 * i + 2], points[4 * i + 3]};
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_revolved_shell(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                  rust::Slice<const double> arcs, double x, double y, double start, double sweep,
                                  double level, double thickness, double story) {
    API_Element element = {};
    Memo memo;
    element.shell.shellClass = API_RevolvedShellID;
    toolDefaults(element, API_ShellID, nullptr);
    API_RevolvedShellData &shell = element.shell.u.revolvedShell;
    API_ShellShapeData &profile = memo.data.shellShapes[0];
    shell.shellShape = shellProfile(points, arcs, profile);
    frame(element.shell.basePlane, {1, 0, 0}, {0, 1, 0}, {0, 0, 1}, {x, y, 0});
    // The axis is the local x, pointing up; the profile starts in the direction of the local y.
    const double c = std::cos(start), s = std::sin(start);
    frame(shell.axisBase, {0, 0, 1}, {c, s, 0}, {-s, c, 0}, {0, 0, 0});
    shell.slantAngle = 0;
    shell.begAngle = 0;
    set(shell.revolutionAngle, sweep);
    set(element.shell.shellBase.level, level);
    set(element.shell.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_ruled_shell(rust::Slice<const double> points1, rust::Slice<const std::int32_t> ends1,
                               rust::Slice<const double> arcs1, rust::Slice<const double> points2,
                               rust::Slice<const std::int32_t> ends2, rust::Slice<const double> arcs2, double x1,
                               double y1, double x2, double y2, double level, double thickness, double story) {
    const double dx = x2 - x1, dy = y2 - y1, length = std::hypot(dx, dy);
    if (!(length > 0))
        throw std::runtime_error("a shell needs two different points for its profiles");
    API_Element element = {};
    Memo memo;
    element.shell.shellClass = API_RuledShellID;
    toolDefaults(element, API_ShellID, nullptr);
    API_RuledShellData &shell = element.shell.u.ruledShell;
    API_ShellShapeData &first = memo.data.shellShapes[0];
    API_ShellShapeData &second = memo.data.shellShapes[1];
    shell.shellShape1 = shellProfile(points1, arcs1, first);
    shell.shellShape2 = shellProfile(points2, arcs2, second);
    frame(element.shell.basePlane, {1, 0, 0}, {0, 1, 0}, {0, 0, 1}, {x1, y1, 0});
    // Profile planes stand square to the line from one to the other: across, up.
    const API_Vector3D across = {dy / length, -dx / length, 0};
    const API_Vector3D back = {-dx / length, -dy / length, 0};
    frame(shell.plane1, across, {0, 0, 1}, back, {0, 0, 0});
    frame(shell.plane2, across, {0, 0, 1}, back, {dx, dy, 0});
    set(element.shell.shellBase.level, level);
    set(element.shell.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_curtain_wall(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                rust::Slice<const double> arcs, double height, double level,
                                rust::Slice<const double> columns, rust::Slice<const double> rows,
                                rust::Slice<const rust::Str> panels, rust::Slice<const std::uint8_t> panelParts,
                                rust::Slice<const std::int32_t> panelEnds,
                                double flipped, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_CurtainWallID, &memo.data);
    // The primary pattern runs along the reference line, the secondary one up.
    curtainWallGrid(memo.data, columns, rows);
    curtainWallPanels(element, memo.data, panels, panelParts, panelEnds);
    // Creation places the base by planeOffset; storyRelLevel is only what is read back.
    if (!std::isnan(level))
        element.curtainWall.planeOffset = element.curtainWall.storyRelLevel = level;
    if (!std::isnan(flipped))
        element.curtainWall.flipped = flipped != 0;
    Int32 **unused = nullptr; // a reference line has no contour ends in the memo
    const API_Polygon line = path(points, ends, arcs, memo.data.coords, unused, memo.data.parcs);
    drop(unused);
    element.curtainWall.nSegments = static_cast<UInt32>(line.nCoords - 1);
    set(element.curtainWall.height, height);
    return create(element, &memo.data, story);
}

rust::Vec<rust::String> arc_curtain_wall_panel_types() {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_CurtainWallID, &memo.data);
    rust::Vec<rust::String> names;
    for (UInt32 i = 0; i < panelTypeCount(memo.data); ++i)
        names.push_back(arc::str(GS::UniString(memo.data.cWallPanelDefaults[i].className)));
    return names;
}

ArcGuid arc_create_stair(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                         rust::Slice<const double> arcs, rust::Slice<const std::int32_t> turns,
                         rust::Slice<const std::int32_t> segments, double height, double width, std::int32_t steps,
                         double riserHeight, double treadDepth, double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_StairID, &memo.data);
    set(element.stair.flightWidth, width);
    set(element.stair.basePlane.basePoint.z, level);
    if (!std::isnan(treadDepth))
        pinTread(element.stair, treadDepth);
    const UInt32 count = risers(element.stair, height, steps, riserHeight);
    API_StairPolylineData &line = memo.data.stairBaseLine;
    line.polygon = path(points, ends, arcs, line.coords, line.pends, line.parcs);
    // The tool's data describe the edges and corners of its own baseline.
    stairTurns(line, turns, segments);
    const ArcGuid guid = create(element, &memo.data, story);
    if (count > 0) {
        API_Element made = {};
        made.header.guid = arc::toApi(guid);
        arc::check(ACAPI_Element_Get(&made));
        if (made.stair.stepNum != count) {
            GS::Array<API_Guid> list;
            list.Push(made.header.guid);
            arc::check(ACAPI_Element_Delete(list));
            throw std::runtime_error("Archicad would lay this stair out with " + std::to_string(made.stair.stepNum) +
                                     " risers instead of " + std::to_string(count));
        }
    }
    return guid;
}

ArcGuid arc_create_railing(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                           rust::Slice<const double> arcs, double height, double level, double toprail,
                           double handrail, double rails, double posts, double handrailHeight, double railHeight,
                           double postOffset, double distribution, double patternSize, double innerPosts,
                           double innerPostGap, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_RailingID, &memo.data);
    API_RailingSegmentType &segment = element.railing.defSegment;
    if (!std::isnan(toprail))
        segment.defToprail.visible = toprail != 0;
    if (!std::isnan(handrail))
        segment.defDefaultHandrail.visible = segment.defHandrails.visible = handrail != 0;
    if (!std::isnan(rails))
        segment.defDefaultRail.visible = segment.defRails.visible = rails != 0;
    if (!std::isnan(posts))
        element.railing.defNode.visible = posts != 0;
    set(segment.defDefaultHandrail.height, handrailHeight);
    set(segment.defHandrails.height, handrailHeight);
    set(segment.defDefaultRail.height, railHeight);
    set(segment.defRails.height, railHeight);
    set(element.railing.defNode.postOffset, postOffset);
    API_RailingDistributionData &repeat = segment.defPattern.distribution;
    if (!std::isnan(distribution)) {
        repeat.type = static_cast<API_DistribTypeID>(static_cast<int>(distribution));
        if (repeat.type == APIDT_Divisions)
            repeat.patternAmount = static_cast<UInt32>(patternSize);
        else
            repeat.length = patternSize;
    }
    API_RailingInnerPostType &inner = segment.defPattern.defInnerPost;
    if (!std::isnan(innerPosts))
        inner.postNum = static_cast<short>(innerPosts);
    set(inner.doublePostOffset, innerPostGap);
    set(element.railing.defSegment.height, height);
    set(element.railing.bottomOffset, level);
    Int32 **unused = nullptr;
    const API_Polygon line = path(points, ends, arcs, memo.data.coords, unused, memo.data.parcs);
    drop(unused);
    // Archicad places a railing by the elevation of its corners above the project zero, and
    // puts it on the active story whatever the element says.
    short target = 0, active = 0;
    const double elevation = storyElevation(story, target, active);
    const double offset = element.railing.bottomOffset;
    drop(memo.data.polyZCoords);
    memo.data.polyZCoords = allocate<double>(line.nCoords + 1);
    for (Int32 i = 1; i <= line.nCoords; ++i)
        (*memo.data.polyZCoords)[i] = elevation + offset;
    element.railing.nVertices = static_cast<UInt32>(line.nCoords);
    const ArcGuid guid = create(element, &memo.data, story);
    if (target != active) {
        API_Element made = {};
        made.header.guid = arc::toApi(guid);
        arc::check(ACAPI_Element_Get(&made));
        API_Element mask = {};
        ACAPI_ELEMENT_MASK_CLEAR(mask);
        made.header.floorInd = target;
        made.railing.bottomOffset = offset;
        ACAPI_ELEMENT_MASK_SET(mask, API_Elem_Head, floorInd);
        ACAPI_ELEMENT_MASK_SET(mask, API_RailingType, bottomOffset);
        arc::check(ACAPI_Element_Change(&made, &mask, nullptr, 0, true));
    }
    return guid;
}

ArcGuid arc_create_wall_dimension(const ArcGuid &wall, double x, double y, double story) {
    API_Element owner = {};
    owner.header.guid = arc::toApi(wall);
    arc::check(ACAPI_Element_Get(&owner));
#if defined(ServerMainVers_2600)
    const bool isWall = owner.header.type.typeID == API_WallID;
#else
    const bool isWall = owner.header.typeID == API_WallID;
#endif
    if (!isWall || owner.wall.type == APIWtyp_Poly || owner.wall.angle != 0)
        throw std::runtime_error("only the thickness of a straight wall can be dimensioned");
    const double dx = owner.wall.endC.x - owner.wall.begC.x, dy = owner.wall.endC.y - owner.wall.begC.y;
    const double length = std::hypot(dx, dy);

    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_DimensionID, &memo.data);
    API_DimensionType &dimension = element.dimension;
    dimension.defStaticDim = false;
    dimension.nDimElem = 2;
    dimension.refC = {x, y};
    dimension.direction.x = -dy / length;
    dimension.direction.y = dx / length;
    drop(memo.data.dimElems);
    memo.data.dimElems = allocate<API_DimElem>(2);
    for (Int32 i = 0; i < 2; ++i) {
        API_DimElem &item = (*memo.data.dimElems)[i];
#if defined(ServerMainVers_2600)
        item.base.base.type = API_ElemType(API_WallID);
#else
        item.base.base.typeID = API_WallID;
#endif
        item.base.base.line = true;
        item.base.base.inIndex = i == 0 ? 11 : 21; // the two faces
        item.base.base.guid = owner.header.guid;
        dimensionPoint(item, dimension);
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_element_dimension(rust::Slice<const ArcGuid> elements, rust::Slice<const double> nearby, double x,
                                    double y, double dx, double dy, double story) {
    struct Point {
        API_Elem_Head header;
        Int32 inIndex;
        UInt32 supplUnId;
        API_Coord at;
        double along;
    };
    std::vector<Point> points;
    for (std::size_t i = 0; i < elements.size(); ++i) {
        Point point = {};
        point.header = headerOf(elements[i]);
#if defined(ServerMainVers_2600)
        const API_ElemTypeID type = point.header.type.typeID;
#else
        const API_ElemTypeID type = point.header.typeID;
#endif
        if (type != API_WallID && type != API_ColumnID && type != API_BeamID && type != API_SlabID &&
            type != API_RoofID && type != API_MeshID && type != API_ObjectID && type != API_LampID)
            throw std::runtime_error(
                "only walls, columns, beams, slabs, roofs, meshes, objects and lamps can be dimensioned this way");
        GS::Array<API_ElementHotspot> hotspots;
        arc::check(ACAPI_Element_GetHotspots(point.header.guid, &hotspots));
        double best = -1;
        for (const API_ElementHotspot &hotspot : hotspots) {
            const double distance = std::hypot(hotspot.second.x - nearby[2 * i], hotspot.second.y - nearby[2 * i + 1]);
            if (best < 0 || distance < best) {
                best = distance;
                point.inIndex = hotspot.first.inIndex;
                point.supplUnId = hotspot.first.supplUnId;
                point.at = {hotspot.second.x, hotspot.second.y};
            }
        }
        if (best < 0)
            throw std::runtime_error("the element has no hotspot to dimension");
        point.along = (point.at.x - x) * dx + (point.at.y - y) * dy;
        points.push_back(point);
    }
    std::sort(points.begin(), points.end(), [](const Point &a, const Point &b) { return a.along < b.along; });

    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_DimensionID, &memo.data);
    API_DimensionType &dimension = element.dimension;
    dimension.defStaticDim = false;
    dimension.nDimElem = static_cast<Int32>(points.size());
    dimension.refC = {x, y};
    dimension.direction.x = dx;
    dimension.direction.y = dy;
    drop(memo.data.dimElems);
    memo.data.dimElems = allocate<API_DimElem>(points.size());
    for (std::size_t i = 0; i < points.size(); ++i) {
        const Point &point = points[i];
        API_DimElem &item = (*memo.data.dimElems)[i];
#if defined(ServerMainVers_2600)
        item.base.base.type = point.header.type;
#else
        item.base.base.typeID = point.header.typeID;
#endif
        item.base.base.inIndex = point.inIndex;
        item.base.base.node_id = point.supplUnId;
        item.base.base.guid = point.header.guid;
        item.base.loc = point.at;
        item.pos = {x + point.along * dx, y + point.along * dy};
        dimensionPoint(item, dimension);
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_group(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : guids)
        list.Push(arc::toApi(guid));
    API_Guid group = APINULLGuid;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Grouping_CreateGroup(list, &group));
#else
    arc::check(ACAPI_ElementGroup_Create(list, &group));
#endif
    return arc::fromApi(group);
}

void arc_set_tag(const ArcGuid &guid, rust::Str tag) {
    API_Elem_Head header = headerOf(guid);
    API_ElementUserData data = {};
    data.dataVersion = 1;
    data.platformSign = GS::Act_Platform_Sign;
    data.dataHdl = BMAllocateHandle(static_cast<GSSize>(tag.size()), ALLOCATE_CLEAR, 0);
    if (data.dataHdl == nullptr)
        throw std::runtime_error("out of memory");
    if (!tag.empty())
        std::memcpy(*data.dataHdl, tag.data(), tag.size());
    const GSErrCode err = ACAPI_Element_SetUserData(&header, &data);
    BMKillHandle(&data.dataHdl);
    arc::check(err);
}

rust::String arc_tag(const ArcGuid &guid) {
    API_Elem_Head header = headerOf(guid);
    API_ElementUserData data = {};
    rust::String out;
    // Fails when this add-on has stored nothing on the element.
    if (ACAPI_Element_GetUserData(&header, &data) == NoError && data.dataHdl != nullptr)
        out = rust::String::lossy(*data.dataHdl, static_cast<std::size_t>(BMGetHandleSize(data.dataHdl)));
    BMKillHandle(&data.dataHdl);
    return out;
}

void arc_report(rust::Str text) {
    ACAPI_WriteReport("%T", false, arc::uni(text).ToPrintf());
}

void arc_undoable(rust::Str name, UndoAction &action) {
    arc::check(ACAPI_CallUndoableCommand(arc::uni(name), [&]() -> GSErrCode {
        return action.run() ? NoError : APIERR_CANCEL;
    }));
}

rust::Vec<ArcGuid> arc_selection() {
    API_SelectionInfo info = {};
    GS::Array<API_Neig> neigs;
    const GSErrCode err = ACAPI_Selection_Get(&info, &neigs, false);
    BMKillHandle(reinterpret_cast<GSHandle *>(&info.marquee.coords));
    rust::Vec<ArcGuid> out;
    if (err == APIERR_NOSEL)
        return out;
    arc::check(err);
    for (const API_Neig &neig : neigs)
        out.push_back(arc::fromApi(neig.guid));
    return out;
}

rust::Vec<ArcGuid> arc_elements(std::int32_t typeId) {
    GS::Array<API_Guid> list;
#if defined(ServerMainVers_2600)
    const API_ElemType type(static_cast<API_ElemTypeID>(typeId));
#else
    const API_ElemTypeID type = static_cast<API_ElemTypeID>(typeId);
#endif
    arc::check(ACAPI_Element_GetElemList(type, &list));
    rust::Vec<ArcGuid> out;
    for (const API_Guid &guid : list)
        out.push_back(arc::fromApi(guid));
    return out;
}

void arc_delete(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : guids)
        list.Push(arc::toApi(guid));
    arc::check(ACAPI_Element_Delete(list));
}
