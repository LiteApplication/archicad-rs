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
constexpr int kChar = 7;
constexpr short kWidth = 380;
constexpr short kLabel = 130;
constexpr short kButton = 100;
constexpr short kPalette = 200;

short toShort(int value) {
    return static_cast<short>((std::min)(value, 32000));
}

DG::Rect rect(int left, int top, int width, int height) {
    return DG::Rect(toShort(left), toShort(top), toShort(left + width), toShort(top + height));
}

short dialogWidth(std::size_t buttons) {
    return toShort((std::max<int>)(kWidth, static_cast<int>(buttons) * (kButton + kGap) + 2 * kMargin));
}

// Lines taken by a wrapped note, assuming about kChar pixels a character.
int noteLines(const rust::String &text, int width) {
    const int perLine = (std::max)(width / kChar, 1);
    int lines = 0;
    int length = 0;
    for (const char c : text) {
        if (c == '\n') {
            lines += (std::max)((length + perLine - 1) / perLine, 1);
            length = 0;
        } else if ((static_cast<unsigned char>(c) & 0xC0) != 0x80) {
            ++length;
        }
    }
    return lines + (std::max)((length + perLine - 1) / perLine, 1);
}

int fieldHeight(const ArcField &field, int width) {
    const int options = static_cast<int>(field.options.size());
    switch (field.kind) {
        case 0:
            return noteLines(field.label, width - 2 * kMargin) * kLine;
        case 5:
            return (std::max)(options, 1) * kRow;
        case 6:
        case 7:
            return (std::min)((std::max)(options, 3), 8) * kLine + 4;
        default:
            return kRow;
    }
}

short dialogHeight(rust::Slice<ArcField> fields, int width) {
    int height = 2 * kMargin + kRow;
    for (std::size_t i = 0; i < fields.size(); ++i)
        height += fieldHeight(fields[i], width) + kGap;
    return toShort(height);
}

// The items of one line.
struct Row {
    std::unique_ptr<DG::LeftText> label;
    std::unique_ptr<DG::TextEdit> text;
    std::unique_ptr<DG::RealEdit> number;
    std::unique_ptr<DG::CheckBox> check;
    std::unique_ptr<DG::PopUp> choice;
    std::vector<std::unique_ptr<DG::RadioButton>> radios;
    std::unique_ptr<DG::SingleSelListBox> single;
    std::unique_ptr<DG::MultiSelListBox> multi;

    DG::ListBox *list() const {
        if (single)
            return single.get();
        return multi.get();
    }

    bool has(const DG::Item *item) const {
        for (const auto &radio : radios) {
            if (item == static_cast<const DG::Item *>(radio.get()))
                return true;
        }
        return item == static_cast<const DG::Item *>(text.get()) ||
               item == static_cast<const DG::Item *>(number.get()) ||
               item == static_cast<const DG::Item *>(check.get()) ||
               item == static_cast<const DG::Item *>(choice.get()) ||
               item == static_cast<const DG::Item *>(list());
    }

    void enable(bool on) {
        if (text)
            text->SetStatus(on);
        if (number)
            number->SetStatus(on);
        if (check)
            check->SetStatus(on);
        if (choice)
            choice->SetStatus(on);
        for (auto &radio : radios)
            radio->SetStatus(on);
        if (list() != nullptr)
            list()->SetStatus(on);
    }

    void write(const ArcField &field) {
        if (text)
            text->SetText(arc::uni(field.text));
        if (number)
            number->SetValue(field.number);
        if (check)
            check->SetState(field.checked);
        if (choice)
            choice->SelectItem(toShort(static_cast<int>(field.selected) + 1));
        if (field.selected < radios.size())
            radios[field.selected]->Select();
        if (list() != nullptr) {
            list()->DeselectItem(DG::ListBox::AllItems);
            for (const std::uint32_t row : field.selection)
                list()->SelectItem(toShort(static_cast<int>(row) + 1));
        }
        enable(field.enabled);
    }

    void read(ArcField &field) const {
        if (text)
            field.text = arc::str(text->GetText());
        if (number)
            field.number = number->GetValue();
        if (check)
            field.checked = check->IsChecked();
        if (choice)
            field.selected = static_cast<std::uint32_t>((std::max)(choice->GetSelectedItem() - 1, 0));
        for (std::size_t i = 0; i < radios.size(); ++i) {
            if (radios[i]->IsSelected())
                field.selected = static_cast<std::uint32_t>(i);
        }
        if (list() != nullptr) {
            field.selection.clear();
            const int count = list()->GetItemCount();
            for (int item = 1; item <= count; ++item) {
                if (isSelected(toShort(item)))
                    field.selection.push_back(static_cast<std::uint32_t>(item - 1));
            }
        }
    }

    bool isSelected(short item) const {
        for (const short selected : list()->GetSelectedItems()) {
            if (selected == item)
                return true;
        }
        return false;
    }
};

class ArcModal final : public DG::ModalDialog,
                       public DG::ButtonItemObserver,
                       public DG::TextEditBaseObserver,
                       public DG::RealEditObserver,
                       public DG::CheckItemObserver,
                       public DG::PopUpObserver,
                       public DG::RadioItemObserver,
                       public DG::ListBoxObserver {
public:
    ArcModal(rust::Str title, rust::Slice<ArcField> fields, rust::Slice<const rust::String> labels,
             ArcHandler &handler, bool watch)
        : DG::ModalDialog(DG::NativePoint(), dialogWidth(labels.size()),
                          dialogHeight(fields, dialogWidth(labels.size())), GS::Guid()),
          fields(fields), handler(handler), watch(watch) {
        const int width = dialogWidth(labels.size());
        const int inputLeft = kMargin + kLabel;
        const int inputWidth = width - kMargin - inputLeft;
        int top = kMargin;
        for (std::size_t i = 0; i < fields.size(); ++i) {
            const ArcField &field = fields[i];
            Row row;
            const int height = fieldHeight(field, width);
            if (field.kind == 0) {
                row.label = std::make_unique<DG::LeftText>(GetReference(), rect(kMargin, top, width - 2 * kMargin, height));
                row.label->SetText(arc::uni(field.label));
            } else if (field.kind != 3) {
                row.label = std::make_unique<DG::LeftText>(GetReference(), rect(kMargin, top + 3, kLabel - kGap, kLine));
                row.label->SetText(arc::uni(field.label));
            }
            const DG::Rect input = rect(inputLeft, top, inputWidth, height);
            switch (field.kind) {
                case 1:
                    row.text = std::make_unique<DG::TextEdit>(GetReference(), input);
                    break;
                case 2:
                    row.number = std::make_unique<DG::RealEdit>(GetReference(), input);
                    break;
                case 3:
                    row.check = std::make_unique<DG::CheckBox>(GetReference(), input);
                    row.check->SetText(arc::uni(field.label));
                    break;
                case 4:
                    row.choice = std::make_unique<DG::PopUp>(GetReference(), input, 10, 4);
                    for (const rust::String &option : field.options) {
                        row.choice->AppendItem();
                        row.choice->SetItemText(DG::PopUp::BottomItem, arc::uni(option));
                    }
                    break;
                case 5: {
                    int radioTop = top;
                    for (const rust::String &option : field.options) {
                        auto radio = std::make_unique<DG::RadioButton>(
                            GetReference(), rect(inputLeft, radioTop, inputWidth, kRow), toShort(static_cast<int>(i) + 1));
                        radio->SetText(arc::uni(option));
                        row.radios.push_back(std::move(radio));
                        radioTop += kRow;
                    }
                    break;
                }
                case 6:
                    row.single = std::make_unique<DG::SingleSelListBox>(
                        GetReference(), input, DG::ListBox::VScroll, DG::ListBox::PartialItems,
                        DG::ListBox::NoHeader, 0, DG::ListBox::Frame);
                    fill(*row.single, field, inputWidth);
                    break;
                case 7:
                    row.multi = std::make_unique<DG::MultiSelListBox>(
                        GetReference(), input, DG::ListBox::VScroll, DG::ListBox::PartialItems,
                        DG::ListBox::NoHeader, 0, DG::ListBox::Frame);
                    fill(*row.multi, field, inputWidth);
                    break;
                default:
                    break;
            }
            if (field.kind != 0)
                row.write(field);
            if (watch)
                observe(row, true);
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
        if (watch) {
            for (Row &row : rows)
                observe(row, false);
        }
    }

    // Lets the change callback set the dialog up. False if it must not be shown.
    bool open() {
        return !watch || notify(-1);
    }

    std::int32_t clicked = -1;

private:
    static void fill(DG::ListBox &list, const ArcField &field, int width) {
        list.SetTabFieldCount(1);
        list.SetTabFieldProperties(1, 0, toShort(width), DG::ListBox::Left, DG::ListBox::EndTruncate);
        list.SetItemHeight(kLine);
        for (const rust::String &option : field.options) {
            list.AppendItem();
            list.SetTabItemText(DG::ListBox::BottomItem, 1, arc::uni(option));
        }
    }

    template <class Control, class Observer>
    static void observe(Control *item, Observer &observer, bool attach) {
        if (item == nullptr)
            return;
        if (attach)
            item->Attach(observer);
        else
            item->Detach(observer);
    }

    void observe(Row &row, bool attach) {
        observe(row.text.get(), static_cast<DG::TextEditBaseObserver &>(*this), attach);
        observe(row.number.get(), static_cast<DG::RealEditObserver &>(*this), attach);
        observe(row.check.get(), static_cast<DG::CheckItemObserver &>(*this), attach);
        observe(row.choice.get(), static_cast<DG::PopUpObserver &>(*this), attach);
        for (auto &radio : row.radios)
            observe(radio.get(), static_cast<DG::RadioItemObserver &>(*this), attach);
        observe(row.list(), static_cast<DG::ListBoxObserver &>(*this), attach);
    }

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

    void TextEditChanged(const DG::TextEditChangeEvent &ev) override { changed(ev.GetSource()); }
    void RealEditChanged(const DG::RealEditChangeEvent &ev) override { changed(ev.GetSource()); }
    void CheckItemChanged(const DG::CheckItemChangeEvent &ev) override { changed(ev.GetSource()); }
    void PopUpChanged(const DG::PopUpChangeEvent &ev) override { changed(ev.GetSource()); }
    void RadioItemChanged(const DG::RadioItemChangeEvent &ev) override { changed(ev.GetSource()); }
    void ListBoxSelectionChanged(const DG::ListBoxSelectionEvent &ev) override { changed(ev.GetSource()); }

    void changed(const DG::Item *source) {
        try {
            // The callback may open a dialog of its own, and move the focus.
            if (busy)
                return;
            for (std::size_t i = 0; i < rows.size(); ++i) {
                if (rows[i].has(source)) {
                    if (!notify(static_cast<std::int32_t>(i)))
                        PostCloseRequest(Cancel);
                    return;
                }
            }
        } catch (...) {
        }
    }

    bool notify(std::int32_t index) {
        read();
        busy = true;
        const bool ok = handler.changed(index, fields);
        for (std::size_t i = 0; ok && i < rows.size(); ++i) {
            if (fields[i].dirty) {
                fields[i].dirty = false;
                rows[i].write(fields[i]);
            }
        }
        busy = false;
        return ok;
    }

    void read() {
        for (std::size_t i = 0; i < rows.size(); ++i)
            rows[i].read(fields[i]);
    }

    rust::Slice<ArcField> fields;
    ArcHandler &handler;
    const bool watch;
    bool busy = false;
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
                               rust::Slice<const rust::String> buttons, ArcHandler &handler, bool watch) {
    ArcModal dialog(title, fields, buttons, handler, watch);
    if (dialog.open())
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
