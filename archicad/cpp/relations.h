#pragma once
#include "cpp/common.h"

struct ArcRelZone;
struct ArcRelConnections;
struct ArcRelOpening;

ArcRelZone arc_relations_zone(const ArcGuid &guid);
ArcRelConnections arc_relations_wall(const ArcGuid &guid);
ArcRelConnections arc_relations_beam(const ArcGuid &guid);
ArcRelOpening arc_relations_opening(const ArcGuid &guid);
rust::Vec<ArcGuid> arc_relations_roof(const ArcGuid &guid);
