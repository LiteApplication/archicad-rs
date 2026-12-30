// Dialogs and palettes made in code with the DG classes, so no resources are needed.
#include "cpp/dialogs.h"
#include "archicad/src/dialogs/bridge.rs.h"

#include "API_Guid.hpp"
#include "DGModule.hpp"

#include <algorithm>
#include <map>

namespace {
constexpr short kMargin = 12;
constexpr short kRow = 23;
constexpr short kGap = 8;
constexpr short kLine = 18;
constexpr short kWidth = 380;
constexpr short kLabel = 130;
constexpr short kButton = 100;
constexpr short kPalette = 200;

short toShort(int value) {
    return static_cast<short>((std::min)(value, 32000));
}

short lines(const rust::String &text) {
    return toShort(1 + static_cast<int>(std::count(text.data(), text.data() + text.size(), '\n')));
}

DG::Rect rect(int left, int top, int width, int height) {
    return DG::Rect(toShort(left), toShort(top), toShort(left + width), toShort(top + height));
}

short dialogWidth(std::size_t buttons) {
    return toShort((std::max<int>)(kWidth, static_cast<int>(buttons) * (kButton + kGap) + 2 * kMargin));
}

short dialogHeight(rust::Slice<ArcField> fields) {
    int height = 2 * kMargin + kRow;
    for (std::size_t i = 0; i < fields.size(); ++i)
        height += (fields[i].kind == 0 ? lines(fields[i].label) * kLine : kRow) + kGap;
    return toShort(height);
}

// The items of one line.
struct Row {
    std::unique_ptr<DG::LeftText> label;
    std::unique_ptr<DG::TextEdit> text;
    std::unique_ptr<DG::RealEdit> number;
    std::unique_ptr<DG::CheckBox> check;
    std::unique_ptr<DG::PopUp> choice;
};

class ArcModal final : public DG::ModalDialog, public DG::ButtonItemObserver {
public:
    ArcModal(rust::Str title, rust::Slice<ArcField> fields, rust::Slice<const rust::String> labels)
        : DG::ModalDialog(DG::NativePoint(), dialogWidth(labels.size()), dialogHeight(fields), GS::Guid()),
          fields(fields) {
        const int width = dialogWidth(labels.size());
        const int inputLeft = kMargin + kLabel;
        const int inputWidth = width - kMargin - inputLeft;
        int top = kMargin;
        for (std::size_t i = 0; i < fields.size(); ++i) {
            const ArcField &field = fields[i];
            Row row;
            int height = kRow;
            if (field.kind == 0) {
                height = lines(field.label) * kLine;
                row.label = std::make_unique<DG::LeftText>(GetReference(), rect(kMargin, top, width - 2 * kMargin, height));
                row.label->SetText(arc::uni(field.label));
            } else if (field.kind != 3) {
                row.label = std::make_unique<DG::LeftText>(GetReference(), rect(kMargin, top + 3, kLabel - kGap, kLine));
                row.label->SetText(arc::uni(field.label));
            }
            const DG::Rect input = rect(inputLeft, top, inputWidth, kRow);
            switch (field.kind) {
                case 1:
                    row.text = std::make_unique<DG::TextEdit>(GetReference(), input);
                    row.text->SetText(arc::uni(field.text));
                    break;
                case 2:
                    row.number = std::make_unique<DG::RealEdit>(GetReference(), input);
                    row.number->SetValue(field.number);
                    break;
                case 3:
                    row.check = std::make_unique<DG::CheckBox>(GetReference(), input);
                    row.check->SetText(arc::uni(field.label));
                    row.check->SetState(field.checked);
                    break;
                case 4:
                    row.choice = std::make_unique<DG::PopUp>(GetReference(), input, 10, 4);
                    for (const rust::String &option : field.options) {
                        row.choice->AppendItem();
                        row.choice->SetItemText(DG::PopUp::BottomItem, arc::uni(option));
                    }
                    row.choice->SelectItem(toShort(static_cast<int>(field.selected) + 1));
                    break;
                default:
                    break;
            }
            rows.push_back(std::move(row));
            top += height + kGap;
        }

        const int count = static_cast<int>(labels.size());
        int left = width - kMargin - count * kButton - (count - 1) * kGap;
        for (const rust::String &label : labels) {
            auto button = std::make_unique<DG::Button>(GetReference(), rect(left, top, kButton, kRow));
            button->SetText(arc::uni(label));
            button->Attach(*this);
            buttons.push_back(std::move(button));
            left += kButton + kGap;
        }
        buttons.front()->SetAsDefault();
        if (buttons.size() > 1)
            buttons.back()->SetAsCancel();

        SetTitle(arc::uni(title));
        ShowItems();
        Center();
    }

    ~ArcModal() {
        for (auto &button : buttons)
            button->Detach(*this);
    }

    std::int32_t clicked = -1;

private:
    void ButtonClicked(const DG::ButtonClickEvent &ev) override {
        // Nothing may be thrown into DG.
        try {
            for (std::size_t i = 0; i < buttons.size(); ++i) {
                if (ev.GetSource() == buttons[i].get()) {
                    read();
                    clicked = static_cast<std::int32_t>(i);
                    PostCloseRequest(Accept);
                    return;
                }
            }
        } catch (...) {
        }
    }

    void read() {
        for (std::size_t i = 0; i < rows.size(); ++i) {
            const Row &row = rows[i];
            ArcField &field = fields[i];
            if (row.text)
                field.text = arc::str(row.text->GetText());
            if (row.number)
                field.number = row.number->GetValue();
            if (row.check)
                field.checked = row.check->IsChecked();
            if (row.choice)
                field.selected = static_cast<std::uint32_t>((std::max)(row.choice->GetSelectedItem() - 1, 0));
        }
    }

    rust::Slice<ArcField> fields;
    std::vector<Row> rows;
    std::vector<std::unique_ptr<DG::Button>> buttons;
};

// Stable across sessions, so that Archicad can remember where the palette was.
API_Guid paletteGuid(rust::Str title) {
    ArcGuid bytes = {};
    for (int half = 0; half < 2; ++half) {
        std::uint64_t hash = 14695981039346656037ull + static_cast<std::uint64_t>(half);
        for (const char c : title) {
            hash ^= static_cast<unsigned char>(c);
            hash *= 1099511628211ull;
        }
        std::memcpy(bytes.bytes + 8 * half, &hash, sizeof hash);
    }
    return arc::toApi(bytes);
}

std::int32_t paletteId(rust::Str title) {
    const ArcGuid guid = arc::fromApi(paletteGuid(title));
    std::int32_t id = 0;
    std::memcpy(&id, guid.bytes, sizeof id);
    return id;
}

class ArcPalette final : public DG::Palette, public DG::ButtonItemObserver, public DG::PanelObserver {
public:
    ArcPalette(std::int32_t id, rust::Str title, rust::Slice<const rust::String> labels)
        : DG::Palette(DG::NativePoint(), kPalette,
                      toShort(static_cast<int>(labels.size()) * (kRow + kGap) - kGap + 2 * kMargin),
                      APIGuid2GSGuid(paletteGuid(title)), DG::Dialog::NoGrow, DG::Dialog::Close),
          id(id) {
        int top = kMargin;
        for (const rust::String &label : labels) {
            auto button = std::make_unique<DG::Button>(GetReference(),
                                                       rect(kMargin, top, kPalette - 2 * kMargin, kRow));
            button->SetText(arc::uni(label));
            button->Attach(*this);
            buttons.push_back(std::move(button));
            names.emplace_back(label.data(), label.size());
            top += kRow + kGap;
        }
        Attach(*this);
        SetTitle(arc::uni(title));
        ShowItems();
        Center();
        BeginEventProcessing();
    }

    ~ArcPalette() {
        EndEventProcessing();
        Detach(*this);
        for (auto &button : buttons)
            button->Detach(*this);
    }

    bool hasButtons(rust::Slice<const rust::String> labels) const {
        if (labels.size() != names.size())
            return false;
        for (std::size_t i = 0; i < names.size(); ++i) {
            if (names[i] != std::string(labels[i].data(), labels[i].size()))
                return false;
        }
        return true;
    }

    void enable(bool on) {
        for (auto &button : buttons) {
            if (on)
                button->Enable();
            else
                button->Disable();
        }
    }

    // Archicad asked for it to be hidden for a while.
    bool suspended = false;

private:
    void ButtonClicked(const DG::ButtonClickEvent &ev) override {
        try {
            for (std::size_t i = 0; i < buttons.size(); ++i) {
                if (ev.GetSource() == buttons[i].get()) {
                    arc_dialogs_click(id, i);
                    return;
                }
            }
        } catch (...) {
        }
    }

    // Only hidden: it cannot be destroyed from its own event, and is reused.
    void PanelCloseRequested(const DG::PanelCloseRequestEvent &, bool *accepted) override {
        try {
            Hide();
        } catch (...) {
        }
        *accepted = true;
    }

    std::int32_t id;
    std::vector<std::unique_ptr<DG::Button>> buttons;
    std::vector<std::string> names;
};

std::map<std::int32_t, std::unique_ptr<ArcPalette>> palettes;

GSErrCode paletteControl(Int32 referenceID, API_PaletteMessageID message, GS::IntPtr param) {
    try {
        const auto found = palettes.find(referenceID);
        ArcPalette *palette = found == palettes.end() ? nullptr : found->second.get();
        switch (message) {
            case APIPalMsg_ClosePalette:
                if (palette != nullptr)
                    palette->Hide();
                break;
            case APIPalMsg_HidePalette_Begin:
                if (palette != nullptr && palette->IsVisible()) {
                    palette->suspended = true;
                    palette->Hide();
                }
                break;
            case APIPalMsg_HidePalette_End:
                if (palette != nullptr && palette->suspended) {
                    palette->suspended = false;
                    palette->Show();
                }
                break;
            case APIPalMsg_DisableItems_Begin:
                if (palette != nullptr)
                    palette->enable(false);
                break;
            case APIPalMsg_DisableItems_End:
                if (palette != nullptr)
                    palette->enable(true);
                break;
            case APIPalMsg_IsPaletteVisible:
                // Palettes are not reopened by Archicad: their functions would not exist yet.
                *reinterpret_cast<bool *>(param) = false;
                break;
            default:
                break;
        }
    } catch (...) {
    }
    return NoError;
}
} // namespace

std::int32_t arc_dialogs_modal(rust::Str title, rust::Slice<ArcField> fields,
                               rust::Slice<const rust::String> buttons) {
    ArcModal dialog(title, fields, buttons);
    dialog.Invoke();
    return dialog.clicked;
}

std::int32_t arc_dialogs_palette(rust::Str title, rust::Slice<const rust::String> buttons) {
    const std::int32_t id = paletteId(title);
    auto found = palettes.find(id);
    if (found == palettes.end()) {
        auto palette = std::make_unique<ArcPalette>(id, title, buttons);
        arc::check(ACAPI_RegisterModelessWindow(
            id, paletteControl,
            API_PalEnabled_FloorPlan | API_PalEnabled_Section | API_PalEnabled_Elevation |
                API_PalEnabled_InteriorElevation | API_PalEnabled_Detail | API_PalEnabled_Worksheet |
                API_PalEnabled_Layout | API_PalEnabled_3D,
            paletteGuid(title)));
        found = palettes.emplace(id, std::move(palette)).first;
        // Unloading would close the palette.
        ACAPI_KeepInMemory(true);
    } else if (!found->second->hasButtons(buttons)) {
        throw std::runtime_error("a palette with this title already has other buttons");
    }
    found->second->suspended = false;
    found->second->Show();
    return id;
}

void arc_dialogs_hide(rust::Str title) {
    const auto found = palettes.find(paletteId(title));
    if (found != palettes.end()) {
        found->second->suspended = false;
        found->second->Hide();
    }
}

void arc_dialogs_close_all() {
    for (const auto &entry : palettes)
        ACAPI_UnregisterModelessWindow(entry.first);
    palettes.clear();
}
