use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use mango_core::Rect;
use mango_css::computed::ComputedStyle;
use mango_css::values::Display;
use mango_paint::{DisplayCommand, DisplayList, ShapeMaskMode};

use crate::box_tree::LayoutBox;

use super::background::paint_background;
use super::borders::build_border_clip_geometry;

struct PartBox {
    border_box: Rect,
    pad_box: Rect,
    content_box: Rect,
    dimensions: crate::dimensions::Dimensions,
    style: Arc<ComputedStyle>,
}

struct CellTableParts {
    row_group: Option<PartBox>,
    row: PartBox,
}

pub(crate) struct TablePartContext {
    col_groups: Vec<PartBox>,
    cols: Vec<PartBox>,
    cells: HashMap<u64, CellTableParts>,
}

thread_local! {
    static TABLE_PART_STACK: RefCell<Vec<TablePartContext>> = const { RefCell::new(Vec::new()) };
}

pub(crate) struct TablePartGuard;

impl Drop for TablePartGuard {
    fn drop(&mut self) {
        TABLE_PART_STACK.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

fn has_visible_bg(s: &ComputedStyle) -> bool {
    (s.background_color != mango_core::Color::TRANSPARENT && s.background_color.a > 0)
        || !s.background_layers.is_empty()
        || s.background_image.is_some()
        || s.background_gradient().is_some()
}

fn should_defer_table_parts(table: &LayoutBox) -> bool {
    fn walk(node: &LayoutBox, has_col_bg: &mut bool, has_cell_shape: &mut bool) {
        if let Some(s) = &node.style {
            match s.display {
                Display::TableColumn | Display::TableColumnGroup if has_visible_bg(s) => {
                    *has_col_bg = true;
                }
                Display::TableCell if s.border_shape().is_some() => {
                    *has_cell_shape = true;
                }
                _ => {}
            }
        }
        if *has_col_bg || *has_cell_shape {
            return;
        }
        for c in &node.children {
            walk(c, has_col_bg, has_cell_shape);
        }
    }
    let mut has_col_bg = false;
    let mut has_cell_shape = false;
    walk(table, &mut has_col_bg, &mut has_cell_shape);
    has_col_bg || has_cell_shape
}

fn make_part_box(node: &LayoutBox) -> Option<PartBox> {
    let s = node.style.as_ref()?.clone();
    if !has_visible_bg(&s) {
        return None;
    }
    Some(PartBox {
        border_box: node.dimensions.border_box(),
        pad_box: node.dimensions.padding_box(),
        content_box: node.dimensions.content,
        dimensions: node.dimensions,
        style: s,
    })
}

pub(crate) fn enter_table_if_needed(table: &LayoutBox) -> Option<TablePartGuard> {
    let disp = table.style.as_ref().map(|s| s.display)?;
    if !matches!(disp, Display::Table | Display::InlineTable) {
        return None;
    }
    if !should_defer_table_parts(table) {
        return None;
    }

    let mut col_groups = Vec::new();
    let mut cols = Vec::new();
    let mut cells = HashMap::new();

    for child in &table.children {
        let disp = child.style.as_ref().map(|s| s.display);
        match disp {
            Some(Display::TableColumnGroup) => {
                if let Some(pb) = make_part_box(child) {
                    col_groups.push(pb);
                }
                for col in &child.children {
                    if col.style.as_ref().map(|s| s.display) == Some(Display::TableColumn)
                        && let Some(pb) = make_part_box(col)
                    {
                        cols.push(pb);
                    }
                }
            }
            Some(Display::TableColumn) => {
                if let Some(pb) = make_part_box(child) {
                    cols.push(pb);
                }
            }
            Some(
                Display::TableRowGroup | Display::TableHeaderGroup | Display::TableFooterGroup,
            ) => {
                let rg_part = make_part_box(child);
                for row in &child.children {
                    if row.style.as_ref().map(|s| s.display) == Some(Display::TableRow) {
                        if let Some(row_part) = make_part_box(row) {
                            for cell in &row.children {
                                if cell.style.as_ref().map(|s| s.display)
                                    == Some(Display::TableCell)
                                {
                                    cells.insert(
                                        cell.box_id,
                                        CellTableParts {
                                            row_group: rg_part.as_ref().map(|p| PartBox {
                                                border_box: p.border_box,
                                                pad_box: p.pad_box,
                                                content_box: p.content_box,
                                                dimensions: p.dimensions,
                                                style: p.style.clone(),
                                            }),
                                            row: PartBox {
                                                border_box: row_part.border_box,
                                                pad_box: row_part.pad_box,
                                                content_box: row_part.content_box,
                                                dimensions: row_part.dimensions,
                                                style: row_part.style.clone(),
                                            },
                                        },
                                    );
                                }
                            }
                        } else if let Some(rg) = &rg_part {
                            for cell in &row.children {
                                if cell.style.as_ref().map(|s| s.display)
                                    == Some(Display::TableCell)
                                {
                                    cells.insert(
                                        cell.box_id,
                                        CellTableParts {
                                            row_group: None,
                                            row: PartBox {
                                                border_box: rg.border_box,
                                                pad_box: rg.pad_box,
                                                content_box: rg.content_box,
                                                dimensions: rg.dimensions,
                                                style: rg.style.clone(),
                                            },
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }
            Some(Display::TableRow) => {
                if let Some(row_part) = make_part_box(child) {
                    for cell in &child.children {
                        if cell.style.as_ref().map(|s| s.display) == Some(Display::TableCell) {
                            cells.insert(
                                cell.box_id,
                                CellTableParts {
                                    row_group: None,
                                    row: PartBox {
                                        border_box: row_part.border_box,
                                        pad_box: row_part.pad_box,
                                        content_box: row_part.content_box,
                                        dimensions: row_part.dimensions,
                                        style: row_part.style.clone(),
                                    },
                                },
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }

    TABLE_PART_STACK.with(|s| {
        s.borrow_mut().push(TablePartContext {
            col_groups,
            cols,
            cells,
        });
    });
    Some(TablePartGuard)
}

pub(crate) fn is_suppressed_table_part(box_node: &LayoutBox) -> bool {
    let Some(disp) = box_node.style.as_ref().map(|s| s.display) else {
        return false;
    };
    if !matches!(
        disp,
        Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableRow
            | Display::TableColumnGroup
            | Display::TableColumn
    ) {
        return false;
    }
    TABLE_PART_STACK.with(|s| !s.borrow().is_empty())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_cell_table_part_backgrounds(
    cell: &LayoutBox,
    cell_style: Option<&ComputedStyle>,
    cell_border_box: Rect,
    cell_pad_box: Rect,
    cell_content_box: Rect,
    offset_x: f32,
    offset_y: f32,
    opacity: f32,
    scroll_x: f32,
    scroll_y: f32,
    list: &mut DisplayList,
) {
    if cell_style.map(|s| s.display) != Some(Display::TableCell) {
        return;
    }
    TABLE_PART_STACK.with(|s| {
        let borrow = s.borrow();
        let Some(ctx) = borrow.last() else {
            return;
        };
        let shift = |r: Rect| Rect::new(r.x() + offset_x, r.y() + offset_y, r.width(), r.height());
        let overlaps_x = |part: &PartBox| -> bool {
            let pr = shift(part.border_box);
            pr.right() > cell_border_box.x() + 0.1 && pr.x() < cell_border_box.right() - 0.1
        };

        let matching_cgs: Vec<&PartBox> = ctx.col_groups.iter().filter(|p| overlaps_x(p)).collect();
        let matching_cols: Vec<&PartBox> = ctx.cols.iter().filter(|p| overlaps_x(p)).collect();
        let cell_entry = ctx.cells.get(&cell.box_id);
        if matching_cgs.is_empty() && matching_cols.is_empty() && cell_entry.is_none() {
            return;
        }

        let has_shape = cell_style.is_some_and(|st| st.border_shape().is_some());
        if has_shape && let Some(cs) = cell_style {
            let geom = build_border_clip_geometry(
                cell,
                cs,
                cell_border_box,
                cell_pad_box,
                cell_content_box,
            );
            list.push(DisplayCommand::PushShapeMask {
                geometry: Box::new(geom),
                mode: ShapeMaskMode::BorderShapeOuter,
            });
        } else {
            list.push(DisplayCommand::PushClip {
                rect: cell_border_box,
            });
        }

        let mut dummy = LayoutBox::new(cell.box_type.clone(), None);
        let mut paint_part = |part: &PartBox, list: &mut DisplayList| {
            dummy.style = Some(part.style.clone());
            dummy.dimensions = part.dimensions;
            paint_background(
                &dummy,
                Some(part.style.as_ref()),
                shift(part.border_box),
                shift(part.pad_box),
                shift(part.content_box),
                opacity,
                scroll_x,
                scroll_y,
                true,
                list,
            );
        };

        for cg in matching_cgs {
            paint_part(cg, list);
        }
        for col in matching_cols {
            paint_part(col, list);
        }
        if let Some(entry) = cell_entry {
            if let Some(rg) = &entry.row_group {
                paint_part(rg, list);
            }
            paint_part(&entry.row, list);
        }

        if has_shape && cell_style.is_some() {
            list.push(DisplayCommand::PopShapeMask);
        } else {
            list.push(DisplayCommand::PopClip);
        }
    });
}
