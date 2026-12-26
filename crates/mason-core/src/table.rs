//! CSS tables: `display: table` and its parts (CSS Tables 3, with the choices browsers make).

use crate::style::utils::resolve_calc;
use crate::style::{
    VerticalAlign, TABLE_CAPTION_BOTTOM, TABLE_CELLS_MIDDLE, TABLE_COLLAPSE, TABLE_FIXED,
    TABLE_PART_CAPTION, TABLE_PART_CELL, TABLE_PART_COLUMN, TABLE_PART_COLUMN_GROUP,
    TABLE_PART_FOOTER_GROUP, TABLE_PART_HEADER_GROUP, TABLE_PART_ROW, TABLE_PART_ROW_GROUP,
    TABLE_PART_TABLE,
};
use crate::tree::{resolved_direction, Id, Tree};
use std::ops::Range;
use taffy::prelude::*;
use taffy::{
    AxisStaticEdge, AxisStaticPosition, Baselines, BoxSizing, CacheTree, Direction, Layout,
    LayoutInput, LayoutOutput, MaybeResolve, OofCandidate, OofCandidates, OofPositioningArea,
    Point, RequestedAxis, ResolveOrZero, RunMode, SizingMode,
};

/// A width or height a box asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Wanted {
    #[default]
    Auto,
    Length(f32),
    /// A fraction of the table's.
    Percent(f32),
}

impl Wanted {
    fn of(value: Dimension) -> Self {
        if value.is_auto() {
            return Self::Auto;
        }
        match value.maybe_resolve(None, resolve_calc) {
            Some(length) => Self::Length(length),
            None => value
                .maybe_resolve(Some(1.0), resolve_calc)
                .map_or(Self::Auto, Self::Percent),
        }
    }

    fn or(self, other: Self) -> Self {
        if self == Self::Auto {
            other
        } else {
            self
        }
    }
}

type Sides = taffy::Rect<f32>;

const NO_SIDES: Sides = taffy::Rect {
    left: 0.0,
    right: 0.0,
    top: 0.0,
    bottom: 0.0,
};

struct Cell {
    node: Id,
    row: usize,
    col: usize,
    rows: usize,
    cols: usize,
    border: Sides,
    /// How far the cell's box reaches out of its place, when borders collapse.
    outset: Sides,
    align: VerticalAlign,
    height: f32,
    baseline: f32,
    /// The height it asks for, of its place.
    least: f32,
    /// Some other box, which sits in its place as it would in a cell.
    wrapped: bool,
}

struct Row {
    node: Option<Id>,
    border: Sides,
    wanted: Wanted,
    height: f32,
    baseline: Option<f32>,
    /// A cell that takes more rows starts here.
    starts_span: bool,
}

struct Section {
    node: Option<Id>,
    part: i8,
    rows: Range<usize>,
    border: Sides,
    wanted: Wanted,
}

#[derive(Clone, Copy, Default)]
struct Column {
    min: f32,
    max: f32,
    percent: Option<f32>,
    /// Its width is a length.
    fixed: bool,
    /// A cell or a `<col>` starts here.
    used: bool,
}

#[derive(Default)]
struct Table {
    captions: Vec<Id>,
    /// Each column box and group with the columns it covers.
    columns: Vec<(Id, Range<usize>)>,
    /// The widths of the `<col>`s.
    wanted: Vec<Wanted>,
    sections: Vec<Section>,
    rows: Vec<Row>,
    cells: Vec<Cell>,
    /// The cell in each place, by row and column.
    places: Vec<Vec<Option<usize>>>,
    /// Boxes out of the flow and the part they are in.
    out_of_flow: Vec<(Id, Id)>,
    hidden: Vec<Id>,
    /// Half the outer borders of a collapsed table.
    edges: Sides,
}

const PLAIN: Size<Option<f32>> = Size {
    width: None,
    height: None,
};

impl Tree {
    /// Tables placed in a line start below their captions.
    pub(crate) fn leave_captions_out(&mut self, placed: impl Iterator<Item = Id>) {
        let mut inner = self.inner_mut();
        if inner.table_captions.is_empty() {
            return;
        }
        for id in placed {
            if let Some((above, height)) = inner.captions_of(id) {
                let layout = &mut inner.nodes[id].unrounded_layout;
                layout.location.y += above;
                layout.size.height = height;
            }
        }
    }

    pub(crate) fn holds_table(&self, id: Id) -> bool {
        let inner = self.inner();
        let is_table = |c: &Id| inner.nodes[*c].style().table_part() == TABLE_PART_TABLE;
        inner
            .boxes(id)
            .is_some_and(|boxes| boxes.iter().any(is_table))
    }

    /// Its rows and cells, without the `blank` texts.
    fn read_table(&self, id: Id, collapse: bool, fixed: bool, blank: &[Id]) -> Table {
        let mut table = Table::default();
        let mut columns = vec![];
        let mut rows: Vec<(Option<Id>, Option<Id>)> = vec![];
        let inner = self.inner();
        let boxes = |of: Id| inner.boxes(of).cloned().unwrap_or_default();
        let border = |of: Id| {
            inner.nodes[of]
                .style()
                .get_border()
                .resolve_or_zero(None, resolve_calc)
        };
        let in_flow = |parent: Id, child: Id, table: &mut Table| {
            let style = inner.nodes[child].style();
            if style.get_display() == Display::None || blank.contains(&child) {
                table.hidden.push(child);
            } else if style.get_position().is_out_of_flow() {
                table.out_of_flow.push((parent, child));
            } else {
                return true;
            }
            false
        };
        // Each row's cells, in the order they paint and lay out.
        let mut contents: Vec<Vec<Id>> = vec![];
        let mut order: Vec<(Section, Vec<(Option<Id>, Vec<Id>)>)> = vec![];
        let section = |node: Option<Id>, part: i8| Section {
            node,
            part,
            rows: 0..0,
            border: node.map_or(NO_SIDES, border),
            wanted: node.map_or(Wanted::Auto, |n| {
                Wanted::of(inner.nodes[n].style().get_size().height)
            }),
        };

        for child in boxes(id) {
            if !in_flow(id, child, &mut table) {
                continue;
            }
            let part = inner.nodes[child].style().table_part();
            match part {
                TABLE_PART_CAPTION => table.captions.push(child),
                TABLE_PART_COLUMN | TABLE_PART_COLUMN_GROUP => columns.push(child),
                TABLE_PART_HEADER_GROUP | TABLE_PART_ROW_GROUP | TABLE_PART_FOOTER_GROUP => {
                    let mut lines: Vec<(Option<Id>, Vec<Id>)> = vec![];
                    for row in boxes(child) {
                        if in_flow(child, row, &mut table) {
                            add_row(&mut lines, row, inner.nodes[row].style().table_part());
                        }
                    }
                    order.push((section(Some(child), part), lines));
                }
                _ => {
                    if order.last().map_or(true, |(s, _)| s.node.is_some()) {
                        order.push((section(None, TABLE_PART_ROW_GROUP), vec![]));
                    }
                    add_row(&mut order.last_mut().unwrap().1, child, part);
                }
            }
        }
        // The first header group comes first and the first footer group last.
        if let Some(at) = order
            .iter()
            .position(|(s, _)| s.part == TABLE_PART_HEADER_GROUP)
        {
            let header = order.remove(at);
            order.insert(0, header);
        }
        if let Some(at) = order
            .iter()
            .position(|(s, _)| s.part == TABLE_PART_FOOTER_GROUP)
        {
            let footer = order.remove(at);
            order.push(footer);
        }

        for (mut section, lines) in order {
            let start = rows.len();
            for (row, cells) in lines {
                let mut list = vec![];
                match row {
                    Some(row) => {
                        for cell in boxes(row) {
                            if in_flow(row, cell, &mut table) {
                                list.push(cell);
                            }
                        }
                    }
                    None => list = cells,
                }
                rows.push((section.node, row));
                contents.push(list);
            }
            section.rows = start..rows.len();
            table.sections.push(section);
        }

        for (_, row) in &rows {
            table.rows.push(Row {
                node: *row,
                border: row.map_or(NO_SIDES, border),
                wanted: row.map_or(Wanted::Auto, |r| {
                    Wanted::of(inner.nodes[r].style().get_size().height)
                }),
                height: 0.0,
                baseline: None,
                starts_span: false,
            });
        }
        table.places = vec![vec![]; rows.len()];
        let default_align = match inner.nodes[id].style().has_table_flag(TABLE_CELLS_MIDDLE) {
            true => VerticalAlign::Middle,
            false => VerticalAlign::Baseline,
        };
        for section in &table.sections {
            for row in section.rows.clone() {
                let mut col = 0;
                for &node in &contents[row] {
                    while table.places[row].get(col).copied().flatten().is_some() {
                        col += 1;
                    }
                    let style = inner.nodes[node].style();
                    let (cols, span) = style.cell_span();
                    let left = section.rows.end - row;
                    let span = span.map_or(left, |s| s.min(left));
                    // A cell without one of its own takes the row's, then the group's.
                    let align = [Some(node), rows[row].1, rows[row].0]
                        .into_iter()
                        .flatten()
                        .find_map(|n| inner.nodes[n].style().own_vertical_align())
                        .unwrap_or(default_align);
                    // A cell without content has no line to put there.
                    let is_cell = style.table_part() == TABLE_PART_CELL;
                    let is_empty = is_cell
                        && !inner.nodes[node].has_measure
                        && !inner.nodes[node].is_text_container()
                        && inner.boxes(node).is_none_or(|b| {
                            b.iter().all(|c| {
                                let style = inner.nodes[*c].style();
                                style.get_display() == Display::None
                                    || style.get_position().is_out_of_flow()
                            })
                        });
                    let align = if is_empty { VerticalAlign::Top } else { align };
                    let index = table.cells.len();
                    for line in &mut table.places[row..row + span] {
                        line.resize(line.len().max(col + cols), None);
                        for place in &mut line[col..col + cols] {
                            place.get_or_insert(index);
                        }
                    }
                    table.cells.push(Cell {
                        node,
                        row,
                        col,
                        rows: span,
                        cols,
                        border: if is_cell { border(node) } else { NO_SIDES },
                        outset: NO_SIDES,
                        align,
                        height: 0.0,
                        baseline: 0.0,
                        least: 0.0,
                        wrapped: !is_cell,
                    });
                    table.rows[row].starts_span |= span > 1;
                    col += cols;
                }
            }
        }

        for node in columns {
            let style = inner.nodes[node].style();
            let own = Wanted::of(style.get_size().width);
            let list = if style.table_part() == TABLE_PART_COLUMN_GROUP {
                boxes(node)
            } else {
                vec![]
            };
            let start = table.wanted.len();
            if list.is_empty() {
                let (span, _) = style.cell_span();
                table.wanted.extend(std::iter::repeat(own).take(span));
            }
            for col in list {
                let style = inner.nodes[col].style();
                let wanted = Wanted::of(style.get_size().width).or(own);
                let first = table.wanted.len();
                table
                    .wanted
                    .extend(std::iter::repeat(wanted).take(style.cell_span().0));
                table.columns.push((col, first..table.wanted.len()));
            }
            table.columns.push((node, start..table.wanted.len()));
        }
        if collapse {
            let rtl = resolved_direction(&inner, id) == Direction::Rtl;
            table.collapse_borders(border(id), rtl, fixed);
        }
        table
    }
}

fn add_row(rows: &mut Vec<(Option<Id>, Vec<Id>)>, child: Id, part: i8) {
    if part == TABLE_PART_ROW {
        return rows.push((Some(child), vec![]));
    }
    match rows.last_mut() {
        Some((None, cells)) => cells.push(child),
        _ => rows.push((None, vec![child])),
    }
}

fn flip(sides: &mut Sides) {
    std::mem::swap(&mut sides.left, &mut sides.right);
}

impl Table {
    fn column_count(&self) -> usize {
        self.places
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(self.wanted.len())
    }

    /// Cells share one line between them, as wide as the widest border there.
    fn collapse_borders(&mut self, mut table: Sides, rtl: bool, fixed: bool) {
        if rtl {
            flip(&mut table);
            self.cells.iter_mut().for_each(|c| flip(&mut c.border));
            self.rows.iter_mut().for_each(|r| flip(&mut r.border));
            self.sections.iter_mut().for_each(|s| flip(&mut s.border));
        }
        let count = self.column_count();
        // Columns nothing starts in are one with the column before them.
        let mut used = vec![fixed; count];
        for (used, wanted) in used.iter_mut().zip(&self.wanted) {
            *used |= *wanted != Wanted::Auto;
        }
        for cell in &self.cells {
            used[cell.col] = true;
        }
        let last_row = self.rows.len();
        let mut section_of = vec![0; last_row];
        for (i, s) in self.sections.iter().enumerate() {
            section_of[s.rows.clone()].fill(i);
        }
        let at = |row: usize, col: usize| {
            self.places[row]
                .get(col)
                .copied()
                .flatten()
                .map_or(NO_SIDES, |c| self.cells[c].border)
        };
        let mut outer = table.map(|b| b / 2.0);
        for box_border in self
            .rows
            .iter()
            .map(|r| r.border)
            .chain(self.sections.iter().map(|s| s.border))
        {
            outer.left = outer.left.max(box_border.left / 2.0);
            outer.right = outer.right.max(box_border.right / 2.0);
        }
        let outsets: Vec<Sides> = self
            .cells
            .iter()
            .map(|cell| {
                let (rows, mut cols) = (
                    cell.row..cell.row + cell.rows,
                    cell.col..cell.col + cell.cols,
                );
                while cols.end < count && !used[cols.end] {
                    cols.end += 1;
                }
                let before = (1..cols.start).rev().find(|c| used[*c]).unwrap_or(0);
                let own = cell.border;
                let mut line = own;
                for r in rows.clone() {
                    let (row, section) = (self.rows[r].border, self.sections[section_of[r]].border);
                    line.left = line.left.max(if cols.start == 0 {
                        table.left.max(row.left).max(section.left)
                    } else {
                        (before..cols.start).fold(0.0, |b, c| b.max(at(r, c).right))
                    });
                    line.right = line.right.max(if cols.end >= count {
                        table.right.max(row.right).max(section.right)
                    } else {
                        at(r, cols.end).left
                    });
                }
                let first = section_of[rows.start];
                let last = section_of[rows.end - 1];
                line.top = line.top.max(self.rows[rows.start].border.top);
                line.bottom = line.bottom.max(self.rows[rows.end - 1].border.bottom);
                if self.sections[first].rows.start == rows.start {
                    line.top = line.top.max(self.sections[first].border.top);
                }
                if self.sections[last].rows.end == rows.end {
                    line.bottom = line.bottom.max(self.sections[last].border.bottom);
                }
                if rows.start == 0 {
                    line.top = line.top.max(table.top);
                } else {
                    line.top = line.top.max(self.rows[rows.start - 1].border.bottom);
                    if section_of[rows.start - 1] != first {
                        line.top = line
                            .top
                            .max(self.sections[section_of[rows.start - 1]].border.bottom);
                    }
                    line.top = cols
                        .clone()
                        .fold(line.top, |t, c| t.max(at(rows.start - 1, c).bottom));
                }
                if rows.end == last_row {
                    line.bottom = line.bottom.max(table.bottom);
                } else {
                    line.bottom = line.bottom.max(self.rows[rows.end].border.top);
                    if section_of[rows.end] != last {
                        line.bottom = line
                            .bottom
                            .max(self.sections[section_of[rows.end]].border.top);
                    }
                    line.bottom = cols
                        .clone()
                        .fold(line.bottom, |b, c| b.max(at(rows.end, c).top));
                }
                if cols.start == 0 {
                    outer.left = outer.left.max(line.left / 2.0);
                }
                if cols.end >= count {
                    outer.right = outer.right.max(line.right / 2.0);
                }
                if rows.start == 0 {
                    outer.top = outer.top.max(line.top / 2.0);
                }
                if rows.end == last_row {
                    outer.bottom = outer.bottom.max(line.bottom / 2.0);
                }
                Sides {
                    left: own.left - line.left / 2.0,
                    right: own.right - line.right / 2.0,
                    top: own.top - line.top / 2.0,
                    bottom: own.bottom - line.bottom / 2.0,
                }
            })
            .collect();
        for (cell, outset) in self.cells.iter_mut().zip(outsets) {
            cell.outset = outset;
        }
        self.edges = outer;
        if rtl {
            flip(&mut self.edges);
            for cell in &mut self.cells {
                flip(&mut cell.border);
                flip(&mut cell.outset);
            }
            self.rows.iter_mut().for_each(|r| flip(&mut r.border));
            self.sections.iter_mut().for_each(|s| flip(&mut s.border));
        }
    }
}

/// Shares `total` out over `columns` (CSS Tables 3, 3.9.3). A `grows` total also widens the
/// columns that have a length.
fn share_width(columns: &[Column], total: f32, grows: bool) -> Vec<f32> {
    let of_percent = |c: &Column| c.percent.map(|p| c.min.max(p * total));
    let min: f32 = columns.iter().map(|c| c.min).sum();
    let total = total.max(min);
    let guess = |auto: fn(&Column) -> f32, fixed: fn(&Column) -> f32, percent: bool| -> Vec<f32> {
        columns
            .iter()
            .map(|c| match of_percent(c) {
                Some(p) if percent => p,
                Some(_) => c.min,
                None if c.fixed => fixed(c),
                None => auto(c),
            })
            .collect()
    };
    let guesses = [
        guess(|c| c.min, |c| c.min, false),
        guess(|c| c.min, |c| c.min, true),
        guess(|c| c.min, |c| c.max, true),
        guess(|c| c.max, |c| c.max, true),
    ];
    for pair in guesses.windows(2) {
        let (low, high): (f32, f32) = (pair[0].iter().sum(), pair[1].iter().sum());
        if total <= high {
            let part = if high > low {
                (total - low) / (high - low)
            } else {
                0.0
            };
            return pair[0]
                .iter()
                .zip(&pair[1])
                .map(|(a, b)| a + (b - a) * part)
                .collect();
        }
    }
    // More than any column asks for.
    let mut widths = guesses[3].clone();
    let spare = total - widths.iter().sum::<f32>();
    let autos = || {
        columns
            .iter()
            .filter(|c| c.used && c.percent.is_none() && !c.fixed)
    };
    let weigh = |weight: &dyn Fn(&Column) -> f32, widths: &mut [f32]| {
        let sum: f32 = columns.iter().map(weight).sum();
        for (w, c) in widths.iter_mut().zip(columns) {
            *w += spare * weight(c) / sum;
        }
    };
    if autos().next().is_some() {
        let wide = autos().any(|c| c.max > 0.0);
        weigh(
            &|c| match c {
                _ if !c.used || c.percent.is_some() || c.fixed => 0.0,
                _ if wide => c.max,
                _ => 1.0,
            },
            &mut widths,
        );
    } else if grows && columns.iter().any(|c| c.used && c.percent.is_none()) {
        let wide = columns
            .iter()
            .any(|c| c.used && c.percent.is_none() && c.max > 0.0);
        weigh(
            &|c| match c {
                _ if !c.used || c.percent.is_some() => 0.0,
                _ if wide => c.max,
                _ => 1.0,
            },
            &mut widths,
        );
    } else if columns.iter().any(|c| c.percent.is_some_and(|p| p > 0.0)) {
        weigh(&|c| c.percent.unwrap_or(0.0), &mut widths);
    }
    widths
}

/// Makes `rows` together `total` high (CSS Tables 3, 3.10.5).
fn share_height(rows: &mut [Row], total: f32, spanned: bool) {
    let spare = total - rows.iter().map(|r| r.height).sum::<f32>();
    if spare <= 0.0 {
        return;
    }
    let grow = |rows: &mut [Row], weight: &dyn Fn(&Row) -> f32| {
        let sum: f32 = rows.iter().map(weight).sum();
        if sum <= 0.0 {
            return false;
        }
        let add: Vec<f32> = rows.iter().map(|r| spare * weight(r) / sum).collect();
        rows.iter_mut().zip(add).for_each(|(r, a)| r.height += a);
        true
    };
    if spanned && rows[1..].iter().any(|r| r.starts_span) {
        grow(&mut rows[1..], &|r| if r.starts_span { 1.0 } else { 0.0 });
        return;
    }
    let auto = |r: &Row| !matches!(r.wanted, Wanted::Length(_));
    if grow(rows, &|r| if auto(r) { r.height } else { 0.0 }) {
        return;
    }
    let empty = |r: &Row| r.height <= 0.0;
    if spanned && rows.iter().all(empty) {
        if let Some(last) = rows.last_mut() {
            last.height = spare;
        }
        return;
    }
    if !spanned && rows.iter().any(empty) {
        grow(rows, &|r| if r.height <= 0.0 { 1.0 } else { 0.0 });
        return;
    }
    grow(rows, &|r| r.height);
}

#[derive(Default)]
struct Captions {
    list: Vec<(Id, bool, Sides, LayoutOutput)>,
    /// The space they take above and below the table's box.
    above: f32,
    below: f32,
}

struct Measured {
    columns: Vec<Column>,
    spacing: Size<f32>,
    /// What is around the columns: the table's border, padding and outer spacing.
    around: Sides,
    /// The widths of the columns can't be less than this, or need be more.
    min: f32,
    max: f32,
    /// Nothing is wide enough for the percentages.
    fills: bool,
}

impl Measured {
    /// The space between the columns before `until`.
    fn gaps(&self, range: Range<usize>) -> f32 {
        let used = self.columns[range]
            .iter()
            .skip(1)
            .filter(|c| c.used)
            .count();
        used as f32 * self.spacing.width
    }
}

impl Tree {
    fn table_child(
        &mut self,
        node: Id,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        axis: RequestedAxis,
        run_mode: RunMode,
    ) -> LayoutOutput {
        let inputs = LayoutInput {
            run_mode,
            sizing_mode: SizingMode::ContentSize,
            axis,
            known_dimensions: known,
            known_dimensions_are_definite: Size {
                width: true,
                height: true,
            },
            parent_size: PLAIN,
            available_space: available,
            vertical_margins_are_collapsible: Line::FALSE,
        };
        // Measuring a height moves what the box holds, so its last full layout no longer stands.
        if run_mode == RunMode::ComputeSize
            && axis == RequestedAxis::Both
            && self.cache_get(node.into(), &inputs).is_none()
        {
            self.inner_mut().nodes[node].cache.clear_final();
        }
        self.compute_child_layout(node.into(), inputs)
    }

    /// A box that isn't a cell, with the size it would have in one.
    fn wrapped_child(
        &mut self,
        node: Id,
        available: Size<AvailableSpace>,
        axis: RequestedAxis,
        run_mode: RunMode,
    ) -> LayoutOutput {
        let basis = available.width.into_option();
        let margin = self.margin_of(node, basis);
        let fills = {
            let inner = self.inner();
            let style = inner.nodes[node].style();
            style.get_size().width.is_auto()
                && style.display_mode() == crate::style::DisplayMode::None
                && style.table_part() != TABLE_PART_TABLE
        };
        let width = basis.map(|w| (w - margin.left - margin.right).max(0.0));
        self.compute_child_layout(
            node.into(),
            LayoutInput {
                run_mode,
                sizing_mode: SizingMode::InherentSize,
                axis,
                known_dimensions: Size {
                    width: width.filter(|_| fills),
                    height: None,
                },
                known_dimensions_are_definite: Size {
                    width: true,
                    height: true,
                },
                parent_size: Size {
                    width: basis,
                    height: None,
                },
                available_space: Size {
                    width: width.map_or(available.width, AvailableSpace::Definite),
                    ..available
                },
                vertical_margins_are_collapsible: Line::FALSE,
            },
        )
    }

    /// The spaces between two tags, which make no cell.
    fn blank_texts(&mut self, table: &Table) -> Vec<Id> {
        let is_text = |cell: &&Cell| {
            let inner = self.inner();
            let node = &inner.nodes[cell.node];
            cell.wrapped && node.is_anonymous && node.has_measure
        };
        let texts: Vec<Id> = table.cells.iter().filter(is_text).map(|c| c.node).collect();
        texts
            .into_iter()
            .filter(|&text| {
                let space = Size {
                    width: AvailableSpace::MaxContent,
                    height: AvailableSpace::MaxContent,
                };
                let axis = RequestedAxis::Horizontal;
                let output = self.wrapped_child(text, space, axis, RunMode::ComputeSize);
                output.size.width == 0.0
            })
            .collect()
    }

    fn measure_columns(&mut self, table: &Table, id: Id, collapse: bool, fixed: bool) -> Measured {
        let mut columns = vec![Column::default(); table.column_count()];
        for (column, wanted) in columns.iter_mut().zip(&table.wanted) {
            column.used = *wanted != Wanted::Auto;
            match *wanted {
                Wanted::Auto => {}
                Wanted::Length(w) => (column.max, column.fixed) = (w, true),
                Wanted::Percent(p) => column.percent = Some(p),
            }
        }
        let (border, padding, spacing) = {
            let inner = self.inner();
            let style = inner.nodes[id].style();
            let border = style.get_border().resolve_or_zero(None, resolve_calc);
            let padding = style.get_padding().resolve_or_zero(None, resolve_calc);
            (border, padding, style.border_spacing())
        };
        let spacing = if collapse { Size::ZERO } else { spacing };
        let around = if collapse {
            table.edges
        } else {
            let side =
                |b: f32, p: f32, s: f32| b + p + if table.cells.is_empty() { 0.0 } else { s };
            Sides {
                left: side(border.left, padding.left, spacing.width),
                right: side(border.right, padding.right, spacing.width),
                top: side(border.top, padding.top, spacing.height),
                bottom: side(border.bottom, padding.bottom, spacing.height),
            }
        };
        let mut spanning = vec![];
        if fixed {
            columns.iter_mut().for_each(|c| c.used = true);
        }
        // The columns' own widths win there.
        let taken: Vec<bool> = columns.iter().map(|c| fixed && c.fixed).collect();
        let shares: Vec<bool> = columns
            .iter()
            .map(|c| fixed && c.percent.is_some())
            .collect();
        for cell in table.cells.iter().filter(|c| !fixed || c.row == 0) {
            if taken[cell.col] && cell.cols == 1 {
                continue;
            }
            columns[cell.col].used = true;
            let (wanted, limits, edges) = if cell.wrapped {
                (Wanted::Auto, (None, None), 0.0)
            } else {
                let inner = self.inner();
                let style = inner.nodes[cell.node].style();
                let padding = style.get_padding().resolve_or_zero(None, resolve_calc);
                let border = cell.border.left + cell.border.right;
                let edges =
                    padding.left + padding.right + border - cell.outset.left - cell.outset.right;
                let extra = match style.get_box_sizing() {
                    BoxSizing::BorderBox => 0.0,
                    BoxSizing::ContentBox => edges,
                };
                let least = |v: Dimension| match Wanted::of(v) {
                    Wanted::Length(w) => Some(w + extra),
                    _ => None,
                };
                let wanted = match Wanted::of(style.get_size().width) {
                    Wanted::Length(w) => Wanted::Length(w + extra),
                    other => other,
                };
                (
                    wanted,
                    (
                        least(style.get_min_size().width),
                        least(style.get_max_size().width),
                    ),
                    edges,
                )
            };
            let ask = |tree: &mut Tree, space: AvailableSpace| {
                let available = Size {
                    width: space,
                    height: AvailableSpace::MaxContent,
                };
                let axis = RequestedAxis::Horizontal;
                if cell.wrapped {
                    let margin = tree.margin_of(cell.node, None);
                    return tree
                        .wrapped_child(cell.node, available, axis, RunMode::ComputeSize)
                        .size
                        .width
                        + margin.left
                        + margin.right;
                }
                tree.table_child(cell.node, PLAIN, available, axis, RunMode::ComputeSize)
                    .size
                    .width
            };
            let (mut min, mut max) = (0.0, 0.0);
            if !fixed {
                min = ask(self, AvailableSpace::MinContent);
                max = ask(self, AvailableSpace::MaxContent);
            }
            // From here on in the size of its place.
            let outset = cell.outset.left + cell.outset.right;
            min = (min - outset).max(limits.0.unwrap_or(0.0));
            max -= outset;
            if let Wanted::Length(w) = wanted {
                max = w.max(edges);
            }
            max = max.min(limits.1.unwrap_or(f32::INFINITY)).max(min);
            let percent = match wanted {
                Wanted::Percent(p) => Some(p),
                _ => None,
            };
            let length = matches!(wanted, Wanted::Length(_));
            if cell.cols == 1 {
                let length = length && !shares[cell.col];
                let column = &mut columns[cell.col];
                column.min = column.min.max(min);
                // A length counts more than what other cells would like.
                if length && !column.fixed {
                    column.max = max;
                } else if length || !column.fixed {
                    column.max = column.max.max(max);
                }
                column.fixed |= length;
                if let Some(p) = percent {
                    column.percent = Some(column.percent.unwrap_or(0.0).max(p));
                }
            } else if fixed {
                // Each column gets an equal part.
                let gaps = spacing.width * (cell.cols - 1) as f32;
                let part = ((max - gaps) / cell.cols as f32).max(0.0);
                for i in cell.col..cell.col + cell.cols {
                    let column = &mut columns[i];
                    if taken[i] {
                        continue;
                    }
                    if length && !shares[i] {
                        (column.max, column.fixed) = (part, true);
                    }
                    if let Some(p) = percent.map(|p| p / cell.cols as f32) {
                        column.percent = Some(column.percent.unwrap_or(0.0).max(p));
                    }
                }
            } else {
                spanning.push((cell.col..cell.col + cell.cols, min, max, percent, length));
            }
        }
        for column in &mut columns {
            column.max = column.max.max(column.min);
        }
        if fixed {
            for column in columns.iter_mut().filter(|c| c.fixed) {
                column.min = column.max;
            }
        }
        let mut measured = Measured {
            columns,
            spacing,
            around,
            min: 0.0,
            max: 0.0,
            fills: false,
        };
        spanning.sort_by_key(|(range, ..)| (range.len(), range.start));
        for (range, min, max, percent, length) in spanning {
            let gaps = measured.gaps(range.clone());
            let columns = &mut measured.columns[range.clone()];
            if let Some(percent) = percent {
                let taken: f32 = columns.iter().filter_map(|c| c.percent).sum();
                let open: Vec<usize> = (0..columns.len())
                    .filter(|i| columns[*i].used && columns[*i].percent.is_none())
                    .collect();
                let left = (percent - taken).max(0.0);
                let sum: f32 = open.iter().map(|i| columns[*i].max).sum();
                if left > 0.0 {
                    for &i in &open {
                        let part = if sum > 0.0 {
                            columns[i].max / sum
                        } else {
                            1.0 / open.len() as f32
                        };
                        columns[i].percent = Some(left * part);
                    }
                }
            }
            let least = share_width(columns, (min - gaps).max(0.0), true);
            let most = share_width(columns, (max - gaps).max(0.0), length);
            for (column, (least, most)) in columns.iter_mut().zip(least.into_iter().zip(most)) {
                column.min = column.min.max(least);
                column.max = column.max.max(most).max(column.min);
            }
        }
        // Together the columns can't take more than all of it.
        let mut left = if fixed { f32::INFINITY } else { 1.0 };
        for percent in measured
            .columns
            .iter_mut()
            .filter_map(|c| c.percent.as_mut())
        {
            *percent = percent.min(left);
            left -= *percent;
        }
        measured.min = measured.columns.iter().map(|c| c.min).sum();
        // Wide enough for the percentages to hold.
        let plain: f32 = measured
            .columns
            .iter()
            .filter(|c| c.percent.is_none())
            .map(|c| c.max)
            .sum();
        let percent: f32 = measured.columns.iter().filter_map(|c| c.percent).sum();
        measured.max = measured.columns.iter().map(|c| c.max).sum();
        for column in &measured.columns {
            if let Some(p) = column.percent.filter(|p| *p > 0.0) {
                measured.max = measured.max.max(column.max / p);
            }
        }
        measured.fills = percent >= 1.0 && plain > 0.0;
        if percent > 0.0 && percent < 1.0 {
            measured.max = measured.max.max(plain / (1.0 - percent));
        }
        measured
    }

    pub(crate) fn compute_table_layout(
        &mut self,
        node_id: NodeId,
        inputs: LayoutInput,
    ) -> LayoutOutput {
        let id: Id = node_id.into();
        let (collapse, fixed, rtl, size, min_size, max_size, own_height) = {
            let inner = self.inner();
            let style = inner.nodes[id].style();
            let parent = inputs.parent_size;
            let around = match style.get_box_sizing() {
                BoxSizing::BorderBox => Size::ZERO,
                BoxSizing::ContentBox => {
                    let padding = style
                        .get_padding()
                        .resolve_or_zero(parent.width, resolve_calc);
                    let border = style
                        .get_border()
                        .resolve_or_zero(parent.width, resolve_calc);
                    Size {
                        width: padding.left + padding.right + border.left + border.right,
                        height: padding.top + padding.bottom + border.top + border.bottom,
                    }
                }
            };
            let resolve = |v: Dimension, basis: Option<f32>, extra: f32| {
                v.maybe_resolve(basis, resolve_calc).map(|v| v + extra)
            };
            let inherent = inputs.sizing_mode == SizingMode::InherentSize;
            let of = |v: Size<Dimension>| {
                if inherent {
                    Size {
                        width: resolve(v.width, parent.width, around.width),
                        height: resolve(v.height, parent.height, around.height),
                    }
                } else {
                    PLAIN
                }
            };
            (
                style.has_table_flag(TABLE_COLLAPSE),
                style.has_table_flag(TABLE_FIXED),
                resolved_direction(&inner, id) == Direction::Rtl,
                of(style.get_size()),
                of(style.get_min_size()),
                of(style.get_max_size()),
                resolve(style.get_size().height, parent.height, 0.0).is_some(),
            )
        };
        let wanted_width = inputs.known_dimensions.width.or(size.width);
        let fixed = fixed && wanted_width.is_some();
        let mut table = self.read_table(id, collapse, fixed, &[]);
        let blank = self.blank_texts(&table);
        if !blank.is_empty() {
            table = self.read_table(id, collapse, fixed, &blank);
        }
        let measured = self.measure_columns(&table, id, collapse, fixed);
        let count = measured.columns.len();
        let around = measured.around;
        let gaps = measured.gaps(0..count);
        let outside = around.left + around.right + gaps;

        // The width of the table's own box, which holds the captions too.
        let caption = self.measure_captions(&table);
        let least = (measured.min + outside).max(caption);
        let width = match (wanted_width, inputs.available_space.width) {
            (Some(width), _) => width,
            (None, AvailableSpace::MinContent) => least,
            (None, AvailableSpace::MaxContent) => measured.max + outside,
            (None, AvailableSpace::Definite(space)) if measured.fills => space,
            (None, AvailableSpace::Definite(space)) => (measured.max + outside).min(space),
        };
        let width = width
            .min(max_size.width.unwrap_or(f32::INFINITY))
            .max(min_size.width.unwrap_or(0.0))
            .max(least);
        if inputs.run_mode == RunMode::ComputeSize && inputs.axis == RequestedAxis::Horizontal {
            return LayoutOutput::from_outer_size(Size { width, height: 0.0 });
        }
        let inside = (width - outside).max(0.0);
        let widths = if fixed {
            share_fixed(&measured.columns, inside)
        } else {
            share_width(&measured.columns, inside, true)
        };
        let mut starts = Vec::with_capacity(count + 1);
        let mut x = around.left;
        for (i, w) in widths.iter().enumerate() {
            if i > 0 && measured.columns[i].used {
                x += measured.spacing.width;
            }
            starts.push(x);
            x += w;
        }
        let width_of = |cell: &Cell| {
            let last = cell.col + cell.cols - 1;
            starts[last] + widths[last] - starts[cell.col]
        };

        // The rows' heights.
        let mut on_line = vec![0; table.rows.len()];
        if let Some(first) = on_line.first_mut() {
            *first = 1;
        }
        for cell in table
            .cells
            .iter()
            .filter(|c| c.align == VerticalAlign::Baseline)
        {
            on_line[cell.row] += 1;
        }
        let mut places_cells = false;
        for i in 0..table.cells.len() {
            let cell = &table.cells[i];
            let w = (width_of(cell) + cell.outset.left + cell.outset.right).max(0.0);
            let node = cell.node;
            let known = Size {
                width: Some(w),
                height: None,
            };
            let available = Size {
                width: AvailableSpace::Definite(w),
                height: AvailableSpace::MaxContent,
            };
            // Boxes only tell their baseline when laid out in full.
            let mode = if (on_line[cell.row] > 1 || cell.rows > 1)
                && cell.align == VerticalAlign::Baseline
            {
                RunMode::PerformLayout
            } else {
                RunMode::ComputeSize
            };
            if cell.wrapped {
                let output = self.wrapped_child(
                    node,
                    available,
                    RequestedAxis::Both,
                    RunMode::PerformLayout,
                );
                let margin = self.margin_of(node, Some(w));
                let baseline = self
                    .first_baseline(node, output.size, Some(w))
                    .or(output.baselines.first)
                    .unwrap_or(output.size.height);
                let cell = &mut table.cells[i];
                cell.height = output.size.height + margin.top + margin.bottom;
                cell.baseline = margin.top + baseline;
                continue;
            }
            if mode == RunMode::PerformLayout {
                self.reset_content(node);
                places_cells = true;
            }
            let output = self.table_child(node, known, available, RequestedAxis::Both, mode);
            // A cell without a line sits on the bottom of its content.
            let bottom = {
                let inner = self.inner();
                let style = inner.nodes[node].style();
                style
                    .get_padding()
                    .resolve_or_zero(Some(w), resolve_calc)
                    .bottom
                    + style
                        .get_border()
                        .resolve_or_zero(None, resolve_calc)
                        .bottom
            };
            let baseline = (mode == RunMode::PerformLayout)
                .then(|| self.first_baseline(node, output.size, Some(w)))
                .flatten()
                .or(output.baselines.first);
            let cell = &mut table.cells[i];
            cell.height = output.size.height;
            cell.baseline = baseline.unwrap_or(cell.height - bottom);
        }
        if places_cells && inputs.run_mode != RunMode::PerformLayout {
            // What the cells hold has moved, so the last full layout is of no use.
            self.cache_clear(id.into());
        }
        self.size_rows(&mut table, measured.spacing.height);
        let gap = measured.spacing.height;
        // A height the parent gives includes the captions, the table's own doesn't.
        let captions = self.lay_captions(id, &table, width, inputs.run_mode);
        let given = inputs.known_dimensions.height.map(|h| {
            if own_height {
                h
            } else {
                h - captions.above - captions.below
            }
        });
        let table_height = given
            .or(size.height)
            .map(|h| h.min(max_size.height.unwrap_or(f32::INFINITY)));
        let table_height = table_height
            .unwrap_or(0.0)
            .max(min_size.height.unwrap_or(0.0));
        let gaps = gap * table.rows.len().saturating_sub(1) as f32;
        let mut height: f32 =
            table.rows.iter().map(|r| r.height).sum::<f32>() + gaps + around.top + around.bottom;
        if table_height > height {
            grow_sections(
                &mut table,
                table_height - height,
                table_height - around.top - around.bottom - gaps,
                gap,
            );
            height = table_height;
        }
        let mut tops = Vec::with_capacity(table.rows.len());
        let mut y = around.top;
        for row in &table.rows {
            tops.push(y);
            y += row.height + gap;
        }
        let baselines = Baselines::from_first(
            table
                .rows
                .first()
                .map(|r| captions.above + around.top + r.baseline.unwrap_or(r.height)),
        );

        let full = Size {
            width,
            height: height + captions.above + captions.below,
        };
        if inputs.run_mode != RunMode::PerformLayout {
            return LayoutOutput::from_sizes_and_baselines(
                full,
                crate::scrollable_overflow_rect_from_size(full),
                baselines,
            );
        }

        if let Some(first) = baselines.first {
            self.nodes_mut()[id].set_baseline(full.height - first);
        }
        self.place_captions(id, captions, height);
        for hidden in std::mem::take(&mut table.hidden) {
            self.set_unrounded_layout(hidden.into(), &Layout::with_order(0));
            self.compute_child_layout(hidden.into(), LayoutInput::HIDDEN);
        }
        let inner_width = width - around.left - around.right;
        let mirror = |x: f32, w: f32, within: f32| if rtl { within - x - w } else { x };
        self.place_columns(
            &table,
            &starts,
            &widths,
            around,
            Size { width, height },
            rtl,
        );
        let mut place = Placed {
            tree: self,
            order: 0,
        };
        let mut far = Size { width, height };
        let mut kept = OofCandidates::new();
        let mut next_cell = 0;
        for section in &table.sections {
            let top = tops
                .get(section.rows.start)
                .copied()
                .unwrap_or(height - around.bottom);
            if section.rows.is_empty() {
                if let Some(node) = section.node {
                    let at = Point {
                        x: around.left,
                        y: top,
                    };
                    place.box_at(
                        node,
                        at,
                        Size {
                            width: inner_width,
                            height: 0.0,
                        },
                        section.border,
                        OofCandidates::new(),
                        &table.out_of_flow,
                    );
                }
                continue;
            }
            let last = section.rows.end - 1;
            let section_height = tops[last] + table.rows[last].height - top;
            let mut in_section = OofCandidates::new();
            let section_at = Point {
                x: around.left,
                y: top,
            };
            for r in section.rows.clone() {
                let row = &table.rows[r];
                let row_at = Point {
                    x: around.left,
                    y: tops[r],
                };
                let mut in_row = OofCandidates::new();
                while let Some(cell) = table.cells.get(next_cell).filter(|c| c.row == r) {
                    next_cell += 1;
                    let end = cell.row + cell.rows - 1;
                    let slot = Size {
                        width: width_of(cell),
                        height: tops[end] + table.rows[end].height - tops[r],
                    };
                    let origin = match (row.node, section.node) {
                        (Some(_), _) => row_at,
                        (None, Some(_)) => section_at,
                        _ => Point::ZERO,
                    };
                    let x = mirror(starts[cell.col] - around.left, slot.width, inner_width)
                        + around.left;
                    let at = Point {
                        x: x - origin.x - cell.outset.left,
                        y: tops[r] - origin.y - cell.outset.top,
                    };
                    let size = Size {
                        width: (slot.width + cell.outset.left + cell.outset.right).max(0.0),
                        height: (slot.height + cell.outset.top + cell.outset.bottom).max(0.0),
                    };
                    let (reach, mut candidates) = place.cell(cell, at, size, row.baseline);
                    far.width = far.width.max(origin.x + reach.width);
                    far.height = far.height.max(origin.y + reach.height);
                    in_row.append(&mut candidates);
                }
                if let Some(node) = row.node {
                    let origin = if section.node.is_some() {
                        section_at
                    } else {
                        Point::ZERO
                    };
                    let at = Point {
                        x: row_at.x - origin.x,
                        y: row_at.y - origin.y,
                    };
                    in_row = place.box_at(
                        node,
                        at,
                        Size {
                            width: inner_width,
                            height: row.height,
                        },
                        row.border,
                        in_row,
                        &table.out_of_flow,
                    );
                }
                in_section.append(&mut in_row);
            }
            if let Some(node) = section.node {
                let size = Size {
                    width: inner_width,
                    height: section_height,
                };
                in_section = place.box_at(
                    node,
                    section_at,
                    size,
                    section.border,
                    in_section,
                    &table.out_of_flow,
                );
            }
            kept.append(&mut in_section);
        }
        let tree = place.tree;
        let border = tree.inner().nodes[id]
            .style()
            .get_border()
            .resolve_or_zero(None, resolve_calc);
        kept.append(&mut out_of_flow_of(tree, id, &table.out_of_flow, border));
        let mut output = LayoutOutput::from_sizes_and_baselines(
            full,
            crate::scrollable_overflow_rect_from_size(far),
            baselines,
        );
        let hoisted = tree
            .inner()
            .hoisted_children
            .get(id)
            .is_some_and(|h| !h.is_empty());
        if !kept.is_empty() || hoisted {
            output.oof_candidates = kept;
            output.oof_positioning_area = Some(area(Size { width, height }, border));
        }
        output
    }

    /// The least width the captions need.
    fn measure_captions(&mut self, table: &Table) -> f32 {
        table.captions.iter().fold(0.0, |least, &caption| {
            let available = Size {
                width: AvailableSpace::MinContent,
                height: AvailableSpace::MaxContent,
            };
            let width = self
                .table_child(
                    caption,
                    PLAIN,
                    available,
                    RequestedAxis::Horizontal,
                    RunMode::ComputeSize,
                )
                .size
                .width;
            let margin = self.margin_of(caption, None);
            least.max(width + margin.left + margin.right)
        })
    }

    /// Moves a cell's content back from where `vertical-align` put it. Without a new layout of
    /// the cell it would still be there.
    fn reset_content(&mut self, id: Id) {
        let moved = self.inner_mut().moved_cells.remove(id);
        if let Some(by) = moved {
            self.move_content(id, -by);
        }
    }

    fn move_content(&mut self, id: Id, by: f32) {
        let mut inner = self.inner_mut();
        for child in inner.boxes(id).cloned().unwrap_or_default() {
            let node = &mut inner.nodes[child];
            let inset = node.style().get_inset();
            // Insets are from the cell's own box.
            let is_free = !node.style().get_position().is_out_of_flow()
                || (inset.top.is_auto() && inset.bottom.is_auto());
            if is_free {
                node.unrounded_layout.location.y += by;
            }
        }
    }

    /// The height of a cell's content when some of it is a part of the cell's own height.
    fn percent_content(&self, id: Id, width: f32) -> Option<f32> {
        let inner = self.inner();
        let boxes = inner.boxes(id)?;
        let in_flow = |c: &&Id| !inner.nodes[**c].style().get_position().is_out_of_flow();
        let is_part = |c: &Id| {
            matches!(
                Wanted::of(inner.nodes[*c].style().get_size().height),
                Wanted::Percent(_)
            )
        };
        if !boxes.iter().filter(in_flow).any(is_part) {
            return None;
        }
        let bottom = boxes.iter().filter(in_flow).fold(0.0f32, |bottom, c| {
            let l = &inner.nodes[*c].unrounded_layout;
            bottom.max(l.location.y + l.size.height + l.margin.bottom)
        });
        let style = inner.nodes[id].style();
        let padding = style
            .get_padding()
            .resolve_or_zero(Some(width), resolve_calc);
        let border = style.get_border().resolve_or_zero(None, resolve_calc);
        Some(bottom + padding.bottom + border.bottom)
    }

    fn margin_of(&self, id: Id, basis: Option<f32>) -> Sides {
        self.inner().nodes[id]
            .style()
            .get_margin()
            .resolve_or_zero(basis, resolve_calc)
    }

    /// Lays the captions out in a table that wide.
    fn lay_captions(&mut self, id: Id, table: &Table, width: f32, mode: RunMode) -> Captions {
        let mut captions = Captions::default();
        let on_table = self.inner().nodes[id]
            .style()
            .has_table_flag(TABLE_CAPTION_BOTTOM);
        for &node in &table.captions {
            let margin = self.margin_of(node, Some(width));
            let bottom = on_table
                || self.inner().nodes[node]
                    .style()
                    .has_table_flag(TABLE_CAPTION_BOTTOM);
            let own = width - margin.left - margin.right;
            let output = self.compute_child_layout(
                node.into(),
                LayoutInput {
                    run_mode: mode,
                    sizing_mode: SizingMode::InherentSize,
                    axis: RequestedAxis::Both,
                    known_dimensions: Size {
                        width: Some(own),
                        height: None,
                    },
                    known_dimensions_are_definite: Size {
                        width: true,
                        height: true,
                    },
                    parent_size: Size {
                        width: Some(width),
                        height: None,
                    },
                    available_space: Size {
                        width: AvailableSpace::Definite(own),
                        height: AvailableSpace::MaxContent,
                    },
                    vertical_margins_are_collapsible: Line::FALSE,
                },
            );
            let taken = output.size.height + margin.top + margin.bottom;
            *if bottom {
                &mut captions.below
            } else {
                &mut captions.above
            } += taken;
            captions.list.push((node, bottom, margin, output));
        }
        captions
    }

    /// Captions are above or below the table's box, whose size they aren't part of.
    fn place_captions(&mut self, id: Id, captions: Captions, height: f32) {
        let (above, below) = (captions.above, captions.below);
        let (mut up, mut down) = (-above, height);
        for (node, bottom, margin, output) in captions.list {
            let y = if bottom { &mut down } else { &mut up };
            let at = Point {
                x: margin.left,
                y: *y + margin.top,
            };
            *y = at.y + output.size.height + margin.bottom;
            self.place_box(node, 0, at, &output, margin, None);
        }
        let mut inner = self.inner_mut();
        if above != 0.0 || below != 0.0 {
            inner.table_captions.insert(id, (above, height));
        } else if !inner.table_captions.is_empty() {
            inner.table_captions.remove(id);
        }
    }

    /// Columns only show a background, behind their cells.
    fn place_columns(
        &mut self,
        table: &Table,
        starts: &[f32],
        widths: &[f32],
        around: Sides,
        size: Size<f32>,
        rtl: bool,
    ) {
        let mut group = Point::ZERO;
        for (node, range) in table.columns.iter().rev() {
            let range = range.start.min(starts.len())..range.end.min(starts.len());
            let mut at = Point { x: 0.0, y: 0.0 };
            let mut output = LayoutOutput::HIDDEN;
            if let Some(last) = range.clone().last() {
                let width = starts[last] + widths[last] - starts[range.start];
                at.x = if rtl {
                    size.width - around.left - around.right - starts[range.start] - width
                        + around.left
                        + around.left
                } else {
                    starts[range.start]
                };
                at.y = around.top;
                output.size = Size {
                    width,
                    height: size.height - around.top - around.bottom,
                };
            }
            let (part, parent) = {
                let inner = self.inner();
                let parent = inner.box_parent(*node);
                let grouped = parent.is_some_and(|p| {
                    inner.nodes[p].style().table_part() == TABLE_PART_COLUMN_GROUP
                });
                (inner.nodes[*node].style().table_part(), grouped)
            };
            if part == TABLE_PART_COLUMN_GROUP {
                group = at;
            } else if parent {
                at = Point {
                    x: at.x - group.x,
                    y: at.y - group.y,
                };
            }
            self.place_box(*node, 0, at, &output, NO_SIDES, None);
        }
    }

    fn place_box(
        &mut self,
        id: Id,
        order: u32,
        at: Point<f32>,
        output: &LayoutOutput,
        margin: Sides,
        padding: Option<Sides>,
    ) {
        let (border, own) = {
            let inner = self.inner();
            let style = inner.nodes[id].style();
            (
                style.get_border().resolve_or_zero(None, resolve_calc),
                style
                    .get_padding()
                    .resolve_or_zero(Some(output.size.width), resolve_calc),
            )
        };
        self.set_unrounded_layout(
            id.into(),
            &Layout {
                order,
                location: at,
                size: output.size,
                scrollable_overflow_rect: output.scrollable_overflow_rect,
                scrollbar_size: Size::ZERO,
                border,
                padding: padding.unwrap_or(own),
                margin,
            },
        );
    }

    fn size_rows(&mut self, table: &mut Table, gap: f32) {
        for cell in &mut table.cells {
            cell.least = if cell.wrapped {
                0.0
            } else {
                let inner = self.inner();
                let style = inner.nodes[cell.node].style();
                let extra = match style.get_box_sizing() {
                    BoxSizing::BorderBox => 0.0,
                    BoxSizing::ContentBox => {
                        let padding = style.get_padding().resolve_or_zero(None, resolve_calc);
                        let border = cell.border.top + cell.border.bottom;
                        padding.top + padding.bottom + border - cell.outset.top - cell.outset.bottom
                    }
                };
                let height = Wanted::of(style.get_size().height);
                let least = Wanted::of(style.get_min_size().height);
                let px = |w| {
                    if let Wanted::Length(l) = w {
                        l + extra
                    } else {
                        0.0
                    }
                };
                px(height).max(px(least))
            };
            let outset = cell.outset.top + cell.outset.bottom;
            let row = &mut table.rows[cell.row];
            if cell.rows == 1 {
                row.height = row.height.max(cell.least).max(cell.height - outset);
                if cell.least > 0.0 && row.wanted == Wanted::Auto {
                    row.wanted = Wanted::Length(cell.least);
                }
            }
            if cell.align == VerticalAlign::Baseline {
                let baseline = cell.baseline - cell.outset.top;
                row.baseline = Some(row.baseline.unwrap_or(0.0).max(baseline));
            }
        }
        for cell in table
            .cells
            .iter()
            .filter(|c| c.align == VerticalAlign::Baseline && c.rows == 1)
        {
            let row = &mut table.rows[cell.row];
            let drop = row.baseline.unwrap_or(0.0) - (cell.baseline - cell.outset.top);
            row.height = row
                .height
                .max(cell.height - cell.outset.top - cell.outset.bottom + drop);
        }
        for row in &mut table.rows {
            row.height = row.height.max(row.baseline.unwrap_or(0.0));
            if let Wanted::Length(h) = row.wanted {
                row.height = row.height.max(h);
            }
        }
        let mut spanning: Vec<&Cell> = table.cells.iter().filter(|c| c.rows > 1).collect();
        spanning.sort_by_key(|c| c.rows);
        for cell in spanning {
            let height = cell
                .least
                .max(cell.height - cell.outset.top - cell.outset.bottom);
            let height = height - gap * (cell.rows - 1) as f32;
            share_height(
                &mut table.rows[cell.row..cell.row + cell.rows],
                height,
                true,
            );
        }
        for section in &table.sections {
            if let Wanted::Length(h) = section.wanted {
                let gaps = gap * section.rows.len().saturating_sub(1) as f32;
                share_height(&mut table.rows[section.rows.clone()], h - gaps, false);
            }
        }
    }
}

/// `table-layout: fixed`: only lengths and percentages count, the rest is split evenly.
fn share_fixed(columns: &[Column], total: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = columns
        .iter()
        .map(|c| match c.percent {
            Some(p) => p * total,
            None if c.fixed => c.max,
            None => 0.0,
        })
        .collect();
    let spare = total - widths.iter().sum::<f32>();
    let autos = columns
        .iter()
        .filter(|c| c.percent.is_none() && !c.fixed)
        .count();
    if spare <= 0.0 {
        // Lengths keep theirs, percentages share the rest.
        let percent: f32 = widths
            .iter()
            .zip(columns)
            .filter(|(_, c)| c.percent.is_some())
            .map(|(w, _)| w)
            .sum();
        if percent > 0.0 {
            let part = ((percent + spare) / percent).max(0.0);
            for (w, _) in widths
                .iter_mut()
                .zip(columns)
                .filter(|(_, c)| c.percent.is_some())
            {
                *w *= part;
            }
        }
        return widths;
    }
    if autos > 0 {
        for (w, _) in widths
            .iter_mut()
            .zip(columns)
            .filter(|(_, c)| c.percent.is_none() && !c.fixed)
        {
            *w = spare / autos as f32;
        }
        return widths;
    }
    let lengths = columns.iter().any(|c| c.percent.is_none());
    let grows = |c: &Column| c.percent.is_none() == lengths;
    let sum: f32 = widths
        .iter()
        .zip(columns)
        .filter(|(_, c)| grows(c))
        .map(|(w, _)| w)
        .sum();
    for (w, _) in widths.iter_mut().zip(columns).filter(|(_, c)| grows(c)) {
        *w += if sum > 0.0 { spare * *w / sum } else { 0.0 };
    }
    widths
}

/// Gives the rows what a table's height leaves over: to percentages first, then to the bodies.
fn grow_sections(table: &mut Table, spare: f32, inside: f32, gap: f32) {
    let mut spare = spare;
    for row in &mut table.rows {
        if let Wanted::Percent(p) = row.wanted {
            let add = (p * inside - row.height).clamp(0.0, spare);
            row.height += add;
            spare -= add;
        }
    }
    if spare <= 0.0 {
        return;
    }
    let body = |s: &Section| s.part == TABLE_PART_ROW_GROUP && !s.rows.is_empty();
    let any = table.sections.iter().any(body);
    // Those with a height of their own come last.
    let sized = |s: &Section| matches!(s.wanted, Wanted::Length(_));
    let any_auto = table.sections.iter().any(|s| body(s) && !sized(s));
    let body = |s: &Section| body(s) && !(any_auto && sized(s));
    let of = |s: &Section| -> f32 { table.rows[s.rows.clone()].iter().map(|r| r.height).sum() };
    let gaps = |s: &Section| gap * s.rows.len().saturating_sub(1) as f32;
    let heights: Vec<f32> = table
        .sections
        .iter()
        .map(|s| {
            if !any || body(s) {
                of(s) + gaps(s)
            } else {
                0.0
            }
        })
        .collect();
    let sum: f32 = heights.iter().sum();
    let takers = table
        .sections
        .iter()
        .filter(|s| !any || body(s))
        .count()
        .max(1);
    for (section, height) in table.sections.iter().zip(heights) {
        if any && !body(section) {
            continue;
        }
        let part = if sum > 0.0 {
            height / sum
        } else {
            1.0 / takers as f32
        };
        let height = height + spare * part - gaps(section);
        share_height(&mut table.rows[section.rows.clone()], height, false);
    }
}

fn area(size: Size<f32>, border: Sides) -> OofPositioningArea {
    OofPositioningArea {
        size: Size {
            width: (size.width - border.left - border.right).max(0.0),
            height: (size.height - border.top - border.bottom).max(0.0),
        },
        offset: Point {
            x: border.left,
            y: border.top,
        },
    }
}

/// The boxes out of the flow written straight in a part of the table.
fn out_of_flow_of(tree: &Tree, parent: Id, all: &[(Id, Id)], border: Sides) -> OofCandidates {
    let mut candidates = OofCandidates::new();
    for (order, &(_, child)) in all.iter().enumerate().filter(|(_, (p, _))| *p == parent) {
        candidates.push(OofCandidate {
            node: child.into(),
            order: order as u32,
            position: tree.inner().nodes[child].style().get_position(),
            static_position: Point {
                x: AxisStaticPosition::from_edge(border.left, AxisStaticEdge::Start),
                y: AxisStaticPosition::from_edge(border.top, AxisStaticEdge::Start),
            },
        });
    }
    candidates
}

struct Placed<'a> {
    tree: &'a mut Tree,
    order: u32,
}

impl Placed<'_> {
    /// How far `position: relative` moves a box.
    fn relative(&self, id: Id) -> Point<f32> {
        let inner = self.tree.inner();
        let style = inner.nodes[id].style();
        if style.get_position() != taffy::Position::Relative {
            return Point::ZERO;
        }
        let inset = style.get_inset();
        let [left, right, top, bottom] = [inset.left, inset.right, inset.top, inset.bottom]
            .map(|v| (!v.is_auto()).then(|| v.resolve_or_zero(None, resolve_calc)));
        Point {
            x: left.or(right.map(|r| -r)).unwrap_or(0.0),
            y: top.or(bottom.map(|b| -b)).unwrap_or(0.0),
        }
    }

    /// Places a row or a group of them, and what it holds out of the flow.
    fn box_at(
        &mut self,
        id: Id,
        at: Point<f32>,
        size: Size<f32>,
        border: Sides,
        mut candidates: OofCandidates,
        out_of_flow: &[(Id, Id)],
    ) -> OofCandidates {
        candidates.append(&mut out_of_flow_of(self.tree, id, out_of_flow, border));
        let hoisted = self
            .tree
            .inner()
            .hoisted_children
            .get(id)
            .is_some_and(|h| !h.is_empty());
        let mut output =
            LayoutOutput::from_sizes(size, crate::scrollable_overflow_rect_from_size(size));
        if !candidates.is_empty() || hoisted {
            output.oof_candidates = candidates;
            output.oof_positioning_area = Some(area(size, border));
            taffy::compute_oof_layout(self.tree, id.into(), &mut output);
        }
        let moved = self.relative(id);
        let at = Point {
            x: at.x + moved.x,
            y: at.y + moved.y,
        };
        self.order += 1;
        self.tree
            .place_box(id, self.order, at, &output, NO_SIDES, Some(NO_SIDES));
        let mut rest = output.oof_candidates.take();
        rest.translate(at);
        rest
    }

    /// Lays a cell out at its size, its content where `vertical-align` puts it. Returns how far
    /// it reaches in its parent and what it leaves out of the flow.
    fn cell(
        &mut self,
        cell: &Cell,
        at: Point<f32>,
        size: Size<f32>,
        baseline: Option<f32>,
    ) -> (Size<f32>, OofCandidates) {
        let id = cell.node;
        let mut free = size.height - cell.height;
        let drop_of = |free: f32| match cell.align {
            VerticalAlign::Middle => free / 2.0,
            VerticalAlign::Bottom => free,
            VerticalAlign::Baseline => {
                baseline.map_or(0.0, |b| b - (cell.baseline - cell.outset.top))
            }
            _ => 0.0,
        };
        let mut lowered = drop_of(free).max(0.0);
        if cell.wrapped {
            let available = Size {
                width: AvailableSpace::Definite(size.width),
                height: AvailableSpace::MaxContent,
            };
            let mut output =
                self.tree
                    .wrapped_child(id, available, RequestedAxis::Both, RunMode::PerformLayout);
            let margin = self.tree.margin_of(id, Some(size.width));
            let by = self.relative(id);
            let at = Point {
                x: at.x + by.x + margin.left,
                y: at.y + by.y + margin.top + lowered,
            };
            self.order += 1;
            self.tree
                .place_box(id, self.order, at, &output, margin, None);
            let mut candidates = output.oof_candidates.take();
            candidates.translate(at);
            let reach = Size {
                width: at.x + output.size.width,
                height: at.y + output.size.height,
            };
            return (reach, candidates);
        }
        self.tree.reset_content(id);
        let mut output = self.tree.compute_child_layout(
            id.into(),
            LayoutInput {
                run_mode: RunMode::PerformLayout,
                sizing_mode: SizingMode::ContentSize,
                axis: RequestedAxis::Both,
                known_dimensions: Size {
                    width: Some(size.width),
                    height: Some(size.height),
                },
                known_dimensions_are_definite: Size {
                    width: true,
                    height: true,
                },
                parent_size: PLAIN,
                available_space: Size {
                    width: AvailableSpace::Definite(size.width),
                    height: AvailableSpace::Definite(size.height),
                },
                vertical_margins_are_collapsible: Line::FALSE,
            },
        );
        output.size = size;
        if lowered > 0.0 && cell.align != VerticalAlign::Baseline {
            if let Some(height) = self.tree.percent_content(id, size.width) {
                free = size.height - height;
                lowered = drop_of(free).max(0.0);
            }
        }
        let mut padding = None;
        if lowered > 0.0 {
            let mut inner = self.tree.inner_mut();
            let own = inner.nodes[id]
                .style()
                .get_padding()
                .resolve_or_zero(Some(size.width), resolve_calc);
            padding = Some(Sides {
                top: own.top + lowered,
                bottom: own.bottom + (free - lowered).max(0.0),
                ..own
            });
            inner.moved_cells.insert(id, lowered);
            drop(inner);
            self.tree.move_content(id, lowered);
            drop_overflow(&mut output, lowered);
        }
        let by = self.relative(id);
        let at = Point {
            x: at.x + by.x,
            y: at.y + by.y,
        };
        self.order += 1;
        self.tree
            .place_box(id, self.order, at, &output, NO_SIDES, padding);
        let clips = {
            let inner = self.tree.inner();
            let overflow = inner.nodes[id].style().get_overflow();
            overflow.x != crate::style::Overflow::Visible
                || overflow.y != crate::style::Overflow::Visible
        };
        let overflow = if clips {
            size
        } else {
            crate::scrollable_overflow_size(output.scrollable_overflow_rect)
        };
        let mut candidates = output.oof_candidates.take();
        candidates.translate(Point {
            x: at.x,
            y: at.y + lowered,
        });
        let reach = Size {
            width: at.x + size.width.max(overflow.width),
            height: at.y + size.height.max(overflow.height),
        };
        (reach, candidates)
    }
}

fn drop_overflow(output: &mut LayoutOutput, by: f32) {
    let bottom = output.scrollable_overflow_rect.bottom();
    output.scrollable_overflow_rect =
        crate::overflow_with_bottom(output.scrollable_overflow_rect, bottom + by);
}

impl crate::Mason {
    /// Where a row, a row group or a column paints its background when a table has space between
    /// its cells: behind each cell that starts in it (x, y, width and height in its box).
    /// `None` when it paints all of its box.
    pub fn table_backdrop(&self, node: Id) -> Option<Vec<[f32; 4]>> {
        let tree = self.0.inner();
        let part_of = |id: Id| tree.nodes[id].style().table_part();
        let part = part_of(tree.nodes.contains_key(node).then_some(node)?);
        if part <= TABLE_PART_TABLE || part == TABLE_PART_CELL || part == TABLE_PART_CAPTION {
            return None;
        }
        let place = |id: Id| {
            let l = tree.placed_layout(id, tree.use_rounding);
            [l.location.x, l.location.y, l.size.width, l.size.height]
        };
        // Its place in the table.
        let mut table = tree.box_parent(node)?;
        let mut own = place(node);
        while part_of(table) > TABLE_PART_TABLE {
            let outer = place(table);
            own[0] += outer[0];
            own[1] += outer[1];
            table = tree.box_parent(table)?;
        }
        let style = tree.nodes[table].style();
        if part_of(table) != TABLE_PART_TABLE || style.has_table_flag(TABLE_COLLAPSE) {
            return None;
        }

        let is_column = part == TABLE_PART_COLUMN || part == TABLE_PART_COLUMN_GROUP;
        let rtl = resolved_direction(&tree, table) == Direction::Rtl;
        let mut cells = vec![];
        let mut boxes = vec![match is_column {
            true => (table, [0.0; 2]),
            false => (node, [own[0], own[1]]),
        }];
        while let Some((parent, at)) = boxes.pop() {
            for &child in tree.boxes(parent).into_iter().flatten() {
                let style = tree.nodes[child].style();
                let is_out = style.get_position().is_out_of_flow();
                if style.get_display() == Display::None || is_out {
                    continue;
                }
                let [x, y, width, height] = place(child);
                let (x, y) = (at[0] + x, at[1] + y);
                match style.table_part() {
                    TABLE_PART_CAPTION | TABLE_PART_COLUMN | TABLE_PART_COLUMN_GROUP => {}
                    TABLE_PART_ROW
                    | TABLE_PART_HEADER_GROUP
                    | TABLE_PART_ROW_GROUP
                    | TABLE_PART_FOOTER_GROUP => boxes.push((child, [x, y])),
                    _ => {
                        let start = if rtl { x + width - 0.5 } else { x + 0.5 };
                        let is_in = !is_column || (start >= own[0] && start <= own[0] + own[2]);
                        if is_in && width > 0.0 && height > 0.0 {
                            cells.push([x - own[0], y - own[1], width, height]);
                        }
                    }
                }
            }
        }
        Some(cells)
    }
}
