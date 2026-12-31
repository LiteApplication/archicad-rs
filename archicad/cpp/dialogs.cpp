// Dialogs and palettes made in code with the DG classes, so no resources are needed.
#include "cpp/dialogs.h"
#include "archicad/src/dialogs/bridge.rs.h"

#include "API_Guid.hpp"
#include "BM.hpp"
#include "DGModule.hpp"
#include "RS.hpp"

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
constexpr short kPaletteMin = 120;
constexpr short kHeader = 20;
constexpr int kColumn = 90;
constexpr int kScrollBar = 20;
constexpr int kTreeLabel = 256;
constexpr short kIcon = 16;
// Written by cargo-archicad: the icon names, and the icons from kIcons on in the same order.
constexpr short kIconNames = 32520;
constexpr short kIcons = 32600;

DG::Icon ownIcon(std::int16_t id) {
    return id == 0 ? DG::Icon() : DG::Icon(ACAPI_GetOwnResModule(), id);
}

// The box of a tree item is one of DG's own icons.
DG::Icon checkIcon(bool checked) {
    return DG::Icon(SysResModule, checked ? DG::TreeView::CheckedIcon : DG::TreeView::UncheckedIcon);
}

short toShort(int value) {
    return static_cast<short>((std::min)(value, 32000));
}

DG::Rect rect(int left, int top, int width, int height) {
    return DG::Rect(toShort(left), toShort(top), toShort(left + width), toShort(top + height));
}

short dialogWidth(rust::Slice<ArcField> fields, std::size_t buttons) {
    int width = (std::max<int>)(kWidth, static_cast<int>(buttons) * (kButton + kGap) + 2 * kMargin);
    // Tables with many columns widen the dialog.
    for (std::size_t i = 0; i < fields.size(); ++i)
        width = (std::max)(width, static_cast<int>(fields[i].columns.size()) * kColumn + kLabel + 4 * kMargin);
    return toShort(width);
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
        case 7: {
            const int columns = static_cast<int>(field.columns.size());
            const int count = columns > 0 ? options / columns : options;
            return (std::min)((std::max)(count, 3), 8) * kLine + 4 + (columns > 0 ? kHeader : 0);
        }
        case 8:
            return 0;
        case 9:
        case 10:
            return (std::min)((std::max)(options, 5), 10) * kLine + 4;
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
    std::unique_ptr<DG::SingleSelTreeView> tree;
    // The tree's items, in the order of the field's options.
    std::vector<Int32> nodes;
    // Of a tree with checkboxes, in the same order; empty for other fields.
    std::vector<bool> checked;
    // The option shown on each line of a list or table, which sorting changes.
    std::vector<std::uint32_t> order;
    bool sortable = false;
    // The column the table is sorted by, counting from 1; 0 if it is not.
    short sortColumn = 0;
    bool descending = false;

    // It needs watching even without a change callback.
    bool active() const { return sortable || !checked.empty(); }

    void toggle(Int32 node) {
        for (std::size_t i = 0; i < checked.size(); ++i) {
            if (nodes[i] == node) {
                checked[i] = !checked[i];
                tree->SetItemStateIcon(node, checkIcon(checked[i]));
            }
        }
    }

    // Lines are 1-based in DG.
    void selectRows(const std::vector<std::uint32_t> &selection) {
        list()->DeselectItem(DG::ListBox::AllItems);
        for (std::size_t line = 0; line < order.size(); ++line) {
            if (std::find(selection.begin(), selection.end(), order[line]) != selection.end())
                list()->SelectItem(toShort(static_cast<int>(line) + 1));
        }
    }

    // In increasing order.
    std::vector<std::uint32_t> selectedRows() const {
        std::vector<std::uint32_t> out;
        for (std::size_t line = 0; line < order.size(); ++line) {
            if (isSelected(toShort(static_cast<int>(line) + 1)))
                out.push_back(order[line]);
        }
        std::sort(out.begin(), out.end());
        return out;
    }

    void sort(const ArcField &field, short column) {
        const std::size_t columns = field.columns.size();
        if (!sortable || column < 1 || static_cast<std::size_t>(column) > columns)
            return;
        const std::vector<std::uint32_t> selection = selectedRows();
        descending = column == sortColumn && !descending;
        sortColumn = column;
        const rust::Vec<std::uint32_t> sorted =
            arc_dialogs_sort({field.options.data(), field.options.size()}, columns,
                             static_cast<std::size_t>(column - 1), descending);
        order.assign(sorted.begin(), sorted.end());
        for (std::size_t line = 0; line < order.size(); ++line) {
            const short item = toShort(static_cast<int>(line) + 1);
            for (std::size_t i = 0; i < columns; ++i)
                list()->SetTabItemText(item, toShort(static_cast<int>(i) + 1),
                                       arc::uni(field.options[order[line] * columns + i]));
            if (order[line] < field.icons.size())
                list()->SetTabItemIcon(item, 1, ownIcon(field.icons[order[line]]));
        }
        selectRows(selection);
        for (std::size_t i = 1; i <= columns; ++i)
            list()->SetHeaderItemArrowType(toShort(static_cast<int>(i)), DG::ListBox::NoArrow);
        list()->SetHeaderItemArrowType(column, descending ? DG::ListBox::Down : DG::ListBox::Up);
    }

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
               item == static_cast<const DG::Item *>(list()) ||
               item == static_cast<const DG::Item *>(tree.get());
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
        if (tree)
            tree->SetStatus(on);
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
        if (list() != nullptr)
            selectRows({field.selection.begin(), field.selection.end()});
        if (!checked.empty()) {
            for (std::size_t i = 0; i < checked.size(); ++i) {
                checked[i] = std::find(field.selection.begin(), field.selection.end(), i) != field.selection.end();
                tree->SetItemStateIcon(nodes[i], checkIcon(checked[i]));
            }
        } else if (tree) {
            tree->DeselectItem(DG::TreeView::AllItems);
            for (const std::uint32_t row : field.selection) {
                if (row < nodes.size())
                    tree->SelectItem(nodes[row]);
            }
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
            for (const std::uint32_t row : selectedRows())
                field.selection.push_back(row);
        }
        if (!checked.empty()) {
            field.selection.clear();
            for (std::size_t i = 0; i < checked.size(); ++i) {
                if (checked[i])
                    field.selection.push_back(static_cast<std::uint32_t>(i));
            }
        } else if (tree) {
            field.selection.clear();
            const Int32 selected = tree->GetSelectedItem();
            for (std::size_t i = 0; i < nodes.size(); ++i) {
                if (nodes[i] == selected)
                    field.selection.push_back(static_cast<std::uint32_t>(i));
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

// A tab page on which items can be created: a panel's reference is protected.
class ArcPage final : public DG::TabPage {
public:
    ArcPage(const DG::TabControl &tabs, short tab, short width, short height)
        : DG::TabPage(tabs, tab, width, height) {}
    using DG::TabPage::GetReference;
};

class ArcModal final : public DG::ModalDialog,
                       public DG::ButtonItemObserver,
                       public DG::TextEditBaseObserver,
                       public DG::RealEditObserver,
                       public DG::CheckItemObserver,
                       public DG::PopUpObserver,
                       public DG::RadioItemObserver,
                       public DG::ListBoxObserver,
                       public DG::TreeViewObserver {
public:
    ArcModal(rust::Str title, rust::Slice<ArcField> fields, rust::Slice<const rust::String> labels,
             ArcHandler &handler, bool watch)
        : DG::ModalDialog(DG::NativePoint(), dialogWidth(fields, labels.size()),
                          dialogHeight(fields, dialogWidth(fields, labels.size())), GS::Guid()),
          fields(fields), handler(handler), watch(watch) {
        const int width = dialogWidth(fields, labels.size());
        rows = std::vector<Row>(fields.size());

        // Fields before the first tab are on the dialog itself.
        std::size_t i = 0;
        int top = kMargin;
        for (; i < fields.size() && fields[i].kind != 8; ++i)
            top += add(i, GetReference(), top, width) + kGap;
        if (i < fields.size())
            top += addTabs(i, top, width) + kGap;
        for (Row &row : rows) {
            if (watch || row.active())
                observe(row, true);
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

        SetClientHeight(toShort(top + kRow + kMargin));
        SetTitle(arc::uni(title));
        ShowItems();
        Center();
    }

    ~ArcModal() {
        for (auto &button : buttons)
            button->Detach(*this);
        for (Row &row : rows) {
            if (watch || row.active())
                observe(row, false);
        }
    }

    // Lets the change callback set the dialog up. False if it must not be shown.
    bool open() {
        return !watch || notify(-1);
    }

    std::int32_t clicked = -1;

private:
    // Creates the items of field i, and returns the height they take.
    int add(std::size_t i, const DG::Panel &parent, int top, int width) {
        const ArcField &field = fields[i];
        Row &row = rows[i];
        const int inputLeft = kMargin + kLabel;
        const int inputWidth = width - kMargin - inputLeft;
        const int height = fieldHeight(field, width);
        if (field.kind == 0) {
            row.label = std::make_unique<DG::LeftText>(parent, rect(kMargin, top, width - 2 * kMargin, height));
            row.label->SetText(arc::uni(field.label));
            return height;
        }
        if (field.kind != 3) {
            row.label = std::make_unique<DG::LeftText>(parent, rect(kMargin, top + 3, kLabel - kGap, kLine));
            row.label->SetText(arc::uni(field.label));
        }
        const DG::Rect input = rect(inputLeft, top, inputWidth, height);
        const bool table = !field.columns.empty();
        const DG::ListBox::HeaderFlag header = table ? DG::ListBox::Header : DG::ListBox::NoHeader;
        const short headerSize = table ? kHeader : 0;
        switch (field.kind) {
            case 1:
                row.text = std::make_unique<DG::TextEdit>(parent, input);
                break;
            case 2:
                row.number = std::make_unique<DG::RealEdit>(parent, input);
                break;
            case 3:
                row.check = std::make_unique<DG::CheckBox>(parent, input);
                row.check->SetText(arc::uni(field.label));
                break;
            case 4:
                row.choice = std::make_unique<DG::PopUp>(parent, input, 10, 4);
                for (const rust::String &option : field.options) {
                    row.choice->AppendItem();
                    row.choice->SetItemText(DG::PopUp::BottomItem, arc::uni(option));
                }
                break;
            case 5: {
                int radioTop = top;
                for (const rust::String &option : field.options) {
                    auto radio = std::make_unique<DG::RadioButton>(
                        parent, rect(inputLeft, radioTop, inputWidth, kRow), toShort(static_cast<int>(i) + 1));
                    radio->SetText(arc::uni(option));
                    row.radios.push_back(std::move(radio));
                    radioTop += kRow;
                }
                break;
            }
            case 6:
                row.single = std::make_unique<DG::SingleSelListBox>(parent, input, DG::ListBox::VScroll,
                                                                    DG::ListBox::PartialItems, header,
                                                                    headerSize, DG::ListBox::Frame);
                fill(*row.single, field, inputWidth);
                prepare(row, field);
                break;
            case 7:
                row.multi = std::make_unique<DG::MultiSelListBox>(parent, input, DG::ListBox::VScroll,
                                                                  DG::ListBox::PartialItems, header,
                                                                  headerSize, DG::ListBox::Frame);
                fill(*row.multi, field, inputWidth);
                prepare(row, field);
                break;
            case 9:
            case 10:
                row.tree = std::make_unique<DG::SingleSelTreeView>(
                    parent, input, toShort(kTreeLabel), DG::TreeView::NoLabelEdit, DG::TreeView::NoDragDrop,
                    DG::TreeView::RootButton, DG::TreeView::Frame);
                if (field.kind == 10) {
                    row.tree->SetStateIconSize(kIcon, kIcon);
                    row.checked.resize(field.options.size());
                }
                fill(*row.tree, field, row.nodes);
                break;
            default:
                break;
        }
        row.write(field);
        return height;
    }

    static void prepare(Row &row, const ArcField &field) {
        const std::size_t columns = (std::max<std::size_t>)(field.columns.size(), 1);
        for (std::size_t i = 0; i < field.options.size() / columns; ++i)
            row.order.push_back(static_cast<std::uint32_t>(i));
        row.sortable = field.sortable;
        if (row.sortable)
            row.list()->SetHeaderPushableButtons(true);
    }

    // Creates the tab control and its pages from field `first`, a tab, to the last one.
    int addTabs(std::size_t first, int top, int width) {
        const int frameWidth = width - 2 * kMargin;
        tabs = std::make_unique<DG::NormalTab>(GetReference(), rect(kMargin, top, frameWidth, 10 * kRow));
        std::vector<std::size_t> starts;
        for (std::size_t i = first; i < fields.size(); ++i) {
            if (fields[i].kind == 8) {
                tabs->AppendItem();
                starts.push_back(i);
                tabs->SetItemText(toShort(static_cast<int>(starts.size())), arc::uni(fields[i].label));
            }
        }
        starts.push_back(fields.size());

        const short clientWidth = tabs->ClientWidthFromFrameWidth(toShort(frameWidth));
        int tallest = kRow;
        for (std::size_t page = 0; page + 1 < starts.size(); ++page) {
            int height = 2 * kMargin - kGap;
            for (std::size_t i = starts[page] + 1; i < starts[page + 1]; ++i)
                height += fieldHeight(fields[i], clientWidth) + kGap;
            tallest = (std::max)(tallest, height);
        }
        const short clientHeight = toShort(tallest);
        tabs->SetClientSize(clientWidth, clientHeight);

        for (std::size_t page = 0; page + 1 < starts.size(); ++page) {
            auto added = std::make_unique<ArcPage>(*tabs, toShort(static_cast<int>(page) + 1), clientWidth,
                                                   clientHeight);
            int pageTop = kMargin;
            for (std::size_t i = starts[page] + 1; i < starts[page + 1]; ++i)
                pageTop += add(i, added->GetReference(), pageTop, clientWidth) + kGap;
            added->ShowItems();
            pages.push_back(std::move(added));
        }
        tabs->SelectItem(1);
        return tabs->FrameHeightFromClientHeight(clientHeight);
    }

    static void fill(DG::ListBox &list, const ArcField &field, int width) {
        const std::size_t columns = field.columns.size();
        const short count = toShort(static_cast<int>((std::max<std::size_t>)(columns, 1)));
        list.SetTabFieldCount(count);
        if (columns > 0) {
            list.SetHeaderSynchronState(false);
            list.SetHeaderItemCount(count);
        }
        const int step = (width - (columns > 0 ? kScrollBar : 0)) / count;
        for (short column = 1; column <= count; ++column) {
            const int left = (column - 1) * step;
            const int right = column == count ? width : left + step;
            list.SetTabFieldProperties(column, toShort(left), toShort(right), DG::ListBox::Left,
                                       DG::ListBox::EndTruncate);
            if (columns > 0) {
                list.SetHeaderItemSize(column, toShort(right - left));
                list.SetHeaderItemText(column, arc::uni(field.columns[column - 1]));
            }
        }
        list.SetItemHeight(kLine);
        for (std::size_t cell = 0; cell < field.options.size(); ++cell) {
            const short column = toShort(static_cast<int>(cell % count) + 1);
            if (column == 1)
                list.AppendItem();
            list.SetTabItemText(DG::ListBox::BottomItem, column, arc::uni(field.options[cell]));
            const std::size_t line = cell / count;
            if (column == 1 && line < field.icons.size())
                list.SetTabItemIcon(DG::ListBox::BottomItem, column, ownIcon(field.icons[line]));
        }
    }

    static void fill(DG::TreeView &tree, const ArcField &field, std::vector<Int32> &nodes) {
        // The last item added at each depth.
        std::vector<Int32> parents;
        if (!field.icons.empty())
            tree.SetNormalIconSize(kIcon, kIcon);
        for (std::size_t i = 0; i < field.options.size() && i < field.depths.size(); ++i) {
            const std::size_t depth = (std::min<std::size_t>)(field.depths[i], parents.size());
            const Int32 parent =
                depth == 0 ? static_cast<Int32>(DG::TreeView::RootItem) : parents[depth - 1];
            const Int32 node = tree.AppendItem(parent);
            tree.SetItemText(node, arc::uni(field.options[i]));
            if (i < field.icons.size())
                tree.SetItemNormalIcon(node, ownIcon(field.icons[i]));
            parents.resize(depth);
            parents.push_back(node);
            nodes.push_back(node);
        }
        for (const Int32 node : nodes)
            tree.ExpandItem(node);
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
        observe(row.tree.get(), static_cast<DG::TreeViewObserver &>(*this), attach);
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
    void TreeViewSelectionChanged(const DG::TreeViewSelectionEvent &ev) override { changed(ev.GetSource()); }

    void ListBoxHeaderItemClicked(const DG::ListBoxHeaderItemClickEvent &ev) override {
        try {
            if (busy)
                return;
            for (std::size_t i = 0; i < rows.size(); ++i) {
                if (static_cast<const DG::ListBox *>(ev.GetSource()) == rows[i].list()) {
                    busy = true;
                    rows[i].sort(fields[i], ev.GetHeaderItem());
                    busy = false;
                    return;
                }
            }
        } catch (...) {
            busy = false;
        }
    }

    void TreeViewStateIconClicked(const DG::TreeViewClickEvent &ev, bool *) override {
        try {
            if (busy)
                return;
            for (Row &row : rows) {
                if (!row.checked.empty() && static_cast<const DG::TreeView *>(ev.GetSource()) == row.tree.get()) {
                    row.toggle(ev.GetTreeItem());
                    changed(ev.GetSource());
                    return;
                }
            }
        } catch (...) {
        }
    }

    void changed(const DG::Item *source) {
        try {
            // The callback may open a dialog of its own, and move the focus.
            if (busy || !watch)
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
    // Destroyed in reverse order: the items before their pages, the pages before the control.
    std::unique_ptr<DG::NormalTab> tabs;
    std::vector<std::unique_ptr<ArcPage>> pages;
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
    ArcPalette(std::int32_t id, rust::Str title, rust::Slice<const rust::String> labels, bool resizable)
        : DG::Palette(DG::NativePoint(), kPalette,
                      toShort(static_cast<int>(labels.size()) * (kRow + kGap) - kGap + 2 * kMargin),
                      APIGuid2GSGuid(paletteGuid(title)), resizable ? DG::Dialog::HGrow : DG::Dialog::NoGrow,
                      DG::Dialog::Close),
          resizable(resizable), id(id) {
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
        if (resizable)
            SetMinClientWidth(kPaletteMin);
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
    const bool resizable;

private:
    // Also when it is docked: the buttons follow the width.
    void PanelResized(const DG::PanelResizeEvent &ev) override {
        try {
            const short change = ev.GetHorizontalChange();
            BeginMoveResizeItems();
            for (auto &button : buttons)
                button->Resize(change, 0);
            EndMoveResizeItems();
        } catch (...) {
        }
    }

    void ButtonClicked(const DG::ButtonClickEvent &ev) override {
        const arc::Stay stay;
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
    const arc::Stay stay;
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

GSErrCode onPetItem(short value) {
    try {
        if (value >= 0)
            arc_dialogs_pet(static_cast<std::size_t>(value));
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

std::int32_t arc_dialogs_palette(rust::Str title, rust::Slice<const rust::String> buttons, bool resizable,
                                 bool dockable) {
    const std::int32_t id = paletteId(title);
    auto found = palettes.find(id);
    if (found == palettes.end()) {
        auto palette = std::make_unique<ArcPalette>(id, title, buttons, resizable);
        arc::check(ACAPI_RegisterModelessWindow(
            id, paletteControl,
            API_PalEnabled_FloorPlan | API_PalEnabled_Section | API_PalEnabled_Elevation |
                API_PalEnabled_InteriorElevation | API_PalEnabled_Detail | API_PalEnabled_Worksheet |
                API_PalEnabled_Layout | API_PalEnabled_3D,
            paletteGuid(title)));
        found = palettes.emplace(id, std::move(palette)).first;
        // Unloading would close the palette.
        arc::keepLoaded();
    } else if (!found->second->hasButtons(buttons)) {
        throw std::runtime_error("a palette with this title already has other buttons");
    } else if (found->second->resizable != resizable) {
        throw std::runtime_error("a palette with this title was already created with another size behaviour");
    }
    found->second->DisableDock(dockable ? DG_DOCK_NONE : DG_DOCK_ALL);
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

void arc_dialogs_dock(rust::Str title, bool docked) {
    const auto found = palettes.find(paletteId(title));
    if (found == palettes.end())
        throw std::runtime_error("no palette with this title has been shown");
    if (docked)
        found->second->Dock();
    else
        found->second->UnDock();
}

bool arc_dialogs_is_docked(rust::Str title) {
    const auto found = palettes.find(paletteId(title));
    return found != palettes.end() && found->second->IsDocked();
}

std::int16_t arc_dialogs_icon(rust::Str name) {
    const GS::UniString wanted = arc::uni(name);
    for (short index = 1;; ++index) {
        GS::UniString found;
        RSGetIndString(&found, kIconNames, index, ACAPI_GetOwnResModule());
        if (found.IsEmpty())
            break;
        if (found == wanted)
            return static_cast<std::int16_t>(kIcons + index - 1);
    }
    throw std::runtime_error("no icon named \"" + std::string(name.data(), name.size()) +
                             "\" in [package.metadata.archicad] of Cargo.toml");
}

void arc_dialogs_pet_palette(rust::Slice<const std::int16_t> icons, std::size_t columns) {
    const std::size_t count = icons.size();
    short **ids = reinterpret_cast<short **>(BMhAll(static_cast<GSSize>(count * sizeof(short))));
    if (ids == nullptr)
        throw std::runtime_error("out of memory");
    for (std::size_t i = 0; i < count; ++i)
        (*ids)[i] = icons[i];

    API_PetPaletteType info = {};
    // Has to differ between palettes with other items.
    info.petPaletteID = icons[0];
    info.nCols = toShort(static_cast<int>(columns));
    info.nRows = toShort(static_cast<int>(count / columns));
    info.petIconIDsHdl = ids;
    info.petIconResModule = ACAPI_GetOwnResModule();
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_Dialog_PetPalette(&info, onPetItem);
#else
    const GSErrCode err = ACAPI_Interface(APIIo_PetPaletteID, &info, reinterpret_cast<void *>(onPetItem));
#endif
    BMhKill(reinterpret_cast<GSHandle *>(&ids));
    arc::check(err);
    // The function behind it has to stay.
    arc::keepLoaded();
}

void arc_dialogs_close_all() {
    for (const auto &entry : palettes)
        ACAPI_UnregisterModelessWindow(entry.first);
    palettes.clear();
}
