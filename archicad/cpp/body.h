#pragma once
#include "cpp/common.h"

#include <memory>
#include <set>

// The data of a body being edited, released with the object.
class ArcBody {
public:
    ArcBody();
    ~ArcBody();
    ArcBody(const ArcBody &) = delete;
    ArcBody &operator=(const ArcBody &) = delete;

    std::uint32_t add_vertex(double x, double y, double z);
    std::int32_t add_edge(std::uint32_t from, std::uint32_t to);
    std::int32_t add_normal(double x, double y, double z);
    void add_polygon(rust::Slice<const std::int32_t> edges, std::int32_t normal, std::int32_t material);
    ArcGuid create_morph(double x, double y, double z, double story, std::int32_t edges);

private:
    void *data = nullptr;
    // Archicad does not document what it does with an index it never handed out.
    std::set<std::int32_t> edgeIds;
    std::set<std::int32_t> normalIds;
};

std::unique_ptr<ArcBody> arc_body_new();
