//! Flex and grid layout. taffy does the maths over our own compact node arrays.

use crate::geom::{Rect, Vec2, rect, vec2};
use crate::text::{TextEngine, TextId};
use taffy::prelude::*;
use taffy::{
    AlignContentKeyword, AlignItemsKeyword, Cache, CacheTree, CoreStyle, FlexboxContainerStyle,
    FlexboxItemStyle, GridItemStyle, LayoutInput, LayoutOutput, Overflow, Point,
    compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_leaf_layout,
    compute_oof_layout, compute_root_layout,
};

/// A length: a plain number is logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Len {
    #[default]
    Auto,
    Px(f32),
    /// Percent of the parent, 0 to 100.
    Pct(f32),
}

/// Percent of the parent.
pub const fn pct(v: f32) -> Len {
    Len::Pct(v)
}

impl From<f32> for Len {
    fn from(v: f32) -> Len {
        Len::Px(v)
    }
}

impl Len {
    fn auto(self) -> LengthPercentageAuto {
        match self {
            Len::Auto => LengthPercentageAuto::auto(),
            Len::Px(v) => LengthPercentageAuto::length(v),
            Len::Pct(v) => LengthPercentageAuto::percent(v / 100.0),
        }
    }
    fn dimension(self) -> Dimension {
        match self {
            Len::Auto => Dimension::auto(),
            Len::Px(v) => Dimension::length(v),
            Len::Pct(v) => Dimension::percent(v / 100.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flow {
    #[default]
    Row,
    Column,
    Grid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Stretch,
    Start,
    Center,
    End,
    Baseline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
    Evenly,
}

/// One grid column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Track {
    #[default]
    Auto,
    Px(f32),
    /// A share of the space left over.
    Fr(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Columns {
    #[default]
    None,
    Tracks([Track; 8], u8),
    /// As many equal columns as fit at this width or more.
    Fill(f32),
}

impl Columns {
    pub fn new(columns: &[Track]) -> Columns {
        debug_assert!(columns.len() <= 8, "at most eight columns");
        let mut tracks = [Track::Auto; 8];
        let n = columns.len().min(8);
        tracks[..n].copy_from_slice(&columns[..n]);
        Columns::Tracks(tracks, n as u8)
    }
}

/// The box of one node. Built through the `Layoutable` methods.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxStyle {
    pub(crate) flow: Flow,
    pub(crate) wrap: bool,
    pub(crate) absolute: bool,
    /// Children may be larger than the box: it scrolls or clips instead of growing.
    pub(crate) contain: [bool; 2],
    pub(crate) size: [Len; 2],
    pub(crate) min: [Len; 2],
    pub(crate) max: [Len; 2],
    pub(crate) basis: Len,
    pub(crate) grow: f32,
    pub(crate) shrink: f32,
    /// Left, top, right, bottom.
    pub(crate) pad: [f32; 4],
    pub(crate) margin: [Len; 4],
    pub(crate) inset: [Len; 4],
    pub(crate) gap: [f32; 2],
    pub(crate) align: Align,
    pub(crate) align_self: Option<Align>,
    pub(crate) justify: Justify,
    pub(crate) aspect: Option<f32>,
    pub(crate) columns: Columns,
    pub(crate) span: u16,
}

impl Default for BoxStyle {
    fn default() -> Self {
        BoxStyle {
            flow: Flow::Row,
            wrap: false,
            absolute: false,
            contain: [false; 2],
            size: [Len::Auto; 2],
            min: [Len::Auto; 2],
            max: [Len::Auto; 2],
            basis: Len::Auto,
            grow: 0.0,
            shrink: 1.0,
            pad: [0.0; 4],
            margin: [Len::Px(0.0); 4],
            inset: [Len::Auto; 4],
            gap: [0.0; 2],
            align: Align::Stretch,
            align_self: None,
            justify: Justify::Start,
            aspect: None,
            columns: Columns::None,
            span: 1,
        }
    }
}

impl BoxStyle {
    /// Takes over whatever size and place the caller gave a widget's box.
    pub(crate) fn merge_size(&mut self, from: &BoxStyle) {
        let plain = BoxStyle::default();
        for i in 0..2 {
            if from.size[i] != plain.size[i] {
                self.size[i] = from.size[i];
            }
            if from.min[i] != plain.min[i] {
                self.min[i] = from.min[i];
            }
            if from.max[i] != plain.max[i] {
                self.max[i] = from.max[i];
            }
        }
        (self.basis, self.grow, self.shrink) = (from.basis, from.grow, from.shrink);
        (self.margin, self.inset, self.absolute) = (from.margin, from.inset, from.absolute);
        (self.align_self, self.span) = (from.align_self, from.span);
    }
}

/// Size and position methods shared by every element and widget.
pub trait Layoutable: Sized {
    #[doc(hidden)]
    fn box_mut(&mut self) -> &mut BoxStyle;

    fn width(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().size[0] = v.into();
        self
    }
    fn height(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().size[1] = v.into();
        self
    }
    fn size(self, w: impl Into<Len>, h: impl Into<Len>) -> Self {
        self.width(w).height(h)
    }
    fn min_width(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().min[0] = v.into();
        self
    }
    fn min_height(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().min[1] = v.into();
        self
    }
    fn max_width(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().max[0] = v.into();
        self
    }
    fn max_height(mut self, v: impl Into<Len>) -> Self {
        self.box_mut().max[1] = v.into();
        self
    }
    /// Width over height, for boxes with only one of them set.
    fn aspect(mut self, ratio: f32) -> Self {
        self.box_mut().aspect = Some(ratio);
        self
    }
    /// Takes a share of the free space, starting from zero: equal `grow` means equal size.
    fn grow(mut self, share: f32) -> Self {
        let b = self.box_mut();
        b.grow = share;
        b.basis = Len::Px(0.0);
        self
    }
    /// Takes a share of the free space on top of its own size.
    fn expand(mut self, share: f32) -> Self {
        self.box_mut().grow = share;
        self
    }
    /// Gives up its room before anything beside it does, down to its smallest size.
    fn yields(mut self) -> Self {
        self.box_mut().shrink = 1000.0;
        self
    }
    /// Never gets smaller than its content or its set size.
    fn rigid(mut self) -> Self {
        self.box_mut().shrink = 0.0;
        self
    }
    fn margin(mut self, v: f32) -> Self {
        self.box_mut().margin = [Len::Px(v); 4];
        self
    }
    fn margin_x(mut self, v: f32) -> Self {
        let m = &mut self.box_mut().margin;
        (m[0], m[2]) = (Len::Px(v), Len::Px(v));
        self
    }
    fn margin_top(mut self, v: f32) -> Self {
        self.box_mut().margin[1] = Len::Px(v);
        self
    }
    fn margin_bottom(mut self, v: f32) -> Self {
        self.box_mut().margin[3] = Len::Px(v);
        self
    }
    fn margin_left(mut self, v: f32) -> Self {
        self.box_mut().margin[0] = Len::Px(v);
        self
    }
    /// Pushes itself and everything after it to the far end of the row or column.
    fn push(mut self) -> Self {
        let m = &mut self.box_mut().margin;
        (m[0], m[1]) = (Len::Auto, Len::Auto);
        self
    }
    fn align_self(mut self, a: Align) -> Self {
        self.box_mut().align_self = Some(a);
        self
    }
    /// How many grid columns it covers.
    fn span(mut self, columns: u16) -> Self {
        self.box_mut().span = columns.max(1);
        self
    }
    /// Out of the flow, `x`, `y` from the parent's top left.
    fn at(mut self, x: impl Into<Len>, y: impl Into<Len>) -> Self {
        let b = self.box_mut();
        b.absolute = true;
        (b.inset[0], b.inset[1]) = (x.into(), y.into());
        self
    }
    /// Out of the flow, by distance from the parent's left, top, right and bottom.
    fn inset(
        mut self,
        left: impl Into<Len>,
        top: impl Into<Len>,
        right: impl Into<Len>,
        bottom: impl Into<Len>,
    ) -> Self {
        let b = self.box_mut();
        b.absolute = true;
        b.inset = [left.into(), top.into(), right.into(), bottom.into()];
        self
    }
    /// Out of the flow, covering the parent.
    fn cover(self) -> Self {
        self.inset(0.0, 0.0, 0.0, 0.0)
    }
}

fn overflow(contain: bool) -> Overflow {
    if contain {
        Overflow::Hidden
    } else {
        Overflow::Visible
    }
}

fn align_items(a: Align) -> AlignItems {
    let keyword = match a {
        Align::Stretch => AlignItemsKeyword::Stretch,
        Align::Start => AlignItemsKeyword::Start,
        Align::Center => AlignItemsKeyword::Center,
        Align::End => AlignItemsKeyword::End,
        Align::Baseline => AlignItemsKeyword::Baseline,
    };
    AlignItems {
        keyword,
        ..Default::default()
    }
}

fn justify_content(j: Justify) -> JustifyContent {
    let keyword = match j {
        Justify::Start => AlignContentKeyword::Start,
        Justify::Center => AlignContentKeyword::Center,
        Justify::End => AlignContentKeyword::End,
        Justify::Between => AlignContentKeyword::SpaceBetween,
        Justify::Evenly => AlignContentKeyword::SpaceEvenly,
    };
    JustifyContent {
        keyword,
        ..Default::default()
    }
}

impl CoreStyle for BoxStyle {
    type CustomIdent = String;

    fn overflow(&self) -> Point<Overflow> {
        Point {
            x: overflow(self.contain[0]),
            y: overflow(self.contain[1]),
        }
    }
    fn position(&self) -> Position {
        if self.absolute {
            Position::Absolute
        } else {
            Position::Relative
        }
    }
    fn inset(&self) -> taffy::Rect<LengthPercentageAuto> {
        sides(self.inset.map(Len::auto))
    }
    fn size(&self) -> Size<Dimension> {
        Size {
            width: self.size[0].dimension(),
            height: self.size[1].dimension(),
        }
    }
    fn min_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: self.min[0].auto(),
            height: self.min[1].auto(),
        }
    }
    fn max_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: self.max[0].auto(),
            height: self.max[1].auto(),
        }
    }
    fn aspect_ratio(&self) -> Option<f32> {
        self.aspect
    }
    fn margin(&self) -> taffy::Rect<LengthPercentageAuto> {
        sides(self.margin.map(Len::auto))
    }
    fn padding(&self) -> taffy::Rect<LengthPercentage> {
        sides(self.pad.map(LengthPercentage::length))
    }
}

fn sides<T: Copy>(v: [T; 4]) -> taffy::Rect<T> {
    taffy::Rect {
        left: v[0],
        top: v[1],
        right: v[2],
        bottom: v[3],
    }
}

impl FlexboxContainerStyle for BoxStyle {
    fn flex_direction(&self) -> FlexDirection {
        if self.flow == Flow::Column {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        }
    }
    fn flex_wrap(&self) -> FlexWrap {
        if self.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        }
    }
    fn gap(&self) -> Size<LengthPercentage> {
        Size {
            width: LengthPercentage::length(self.gap[0]),
            height: LengthPercentage::length(self.gap[1]),
        }
    }
    fn align_content(&self) -> AlignContent {
        justify_content(Justify::Start)
    }
    fn align_items(&self) -> AlignItems {
        align_items(self.align)
    }
    fn justify_content(&self) -> JustifyContent {
        justify_content(self.justify)
    }
}

impl FlexboxItemStyle for BoxStyle {
    fn flex_basis(&self) -> Dimension {
        self.basis.dimension()
    }
    fn flex_grow(&self) -> f32 {
        self.grow
    }
    fn flex_shrink(&self) -> f32 {
        self.shrink
    }
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self.map(align_items)
    }
}

impl taffy::OofItemStyle for BoxStyle {
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self.map(align_items)
    }
}

impl GridItemStyle for BoxStyle {
    fn grid_column(&self) -> Line<GridPlacement<Self::CustomIdent>> {
        Line {
            start: GridPlacement::Span(self.span),
            end: GridPlacement::Auto,
        }
    }
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self.map(align_items)
    }
}

/// How a node without children gets its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Measure {
    #[default]
    None,
    Fixed(Vec2),
    /// `max_lines` 0 wraps freely; `cut` lets the text shrink below its longest word.
    Text {
        id: TextId,
        max_lines: u16,
        cut: bool,
    },
}

pub(crate) const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    pub parent: u32,
    pub first: u32,
    pub last: u32,
    pub next: u32,
    pub count: u32,
}

/// The nodes of one frame, in the order they were made: parents before children.
#[derive(Default)]
pub(crate) struct Tree {
    pub links: Vec<Link>,
    pub boxes: Vec<BoxStyle>,
    pub measures: Vec<Measure>,
    /// Position relative to the parent, and size. Kept while nothing that matters changes.
    pub placed: Vec<Rect>,
    before: Previous,
    caches: Vec<Cache>,
    grids: Vec<Option<Box<Style>>>,
    no_grid: Style,
    hoisted: Vec<Vec<NodeId>>,
}

/// Last frame's input, to tell whether its result still holds.
#[derive(Default)]
struct Previous {
    parents: Vec<u32>,
    boxes: Vec<BoxStyle>,
    measures: Vec<Measure>,
    space: Vec2,
}

impl Tree {
    pub fn clear(&mut self) {
        self.links.clear();
        self.boxes.clear();
        self.measures.clear();
    }

    pub fn add(&mut self, parent: u32, style: BoxStyle, measure: Measure) -> u32 {
        let i = self.links.len() as u32;
        let mut style = style;
        if parent != NONE {
            self.fit_flow(parent, &mut style);
            self.fit_column(parent, &mut style);
        }
        self.links.push(Link {
            parent,
            first: NONE,
            last: NONE,
            next: NONE,
            count: 0,
        });
        self.boxes.push(style);
        self.measures.push(measure);
        if parent != NONE {
            let last = self.links[parent as usize].last;
            if last == NONE {
                self.links[parent as usize].first = i;
            } else {
                self.links[last as usize].next = i;
            }
            let p = &mut self.links[parent as usize];
            p.last = i;
            p.count += 1;
        }
        i
    }

    /// A size that was set is kept: only boxes that size themselves give way when space runs
    /// out. And `push` works along the parent's direction only.
    fn fit_flow(&self, parent: u32, style: &mut BoxStyle) {
        let main = usize::from(self.boxes[parent as usize].flow == Flow::Column);
        if matches!(style.size[main], Len::Px(_)) && style.min[main] == Len::Auto {
            style.shrink = 0.0;
        }
        if style.margin[0] == Len::Auto && style.margin[1] == Len::Auto {
            style.margin[1 - main] = Len::Px(0.0);
        }
    }

    /// Gives the next child of a row with columns the width of its column.
    fn fit_column(&self, parent: u32, style: &mut BoxStyle) {
        let p = &self.boxes[parent as usize];
        let (Flow::Row, Columns::Tracks(tracks, n), false) = (p.flow, p.columns, style.absolute)
        else {
            return;
        };
        match tracks
            .get(self.links[parent as usize].count as usize)
            .filter(|_| n > 0)
        {
            Some(Track::Px(w)) => {
                (style.size[0], style.min[0], style.shrink) = (Len::Px(*w), Len::Px(0.0), 0.0);
            }
            Some(Track::Fr(share)) => {
                (style.basis, style.grow, style.min[0]) = (Len::Px(0.0), *share, Len::Px(0.0));
            }
            _ => {}
        }
    }

    fn unchanged(&self, space: Vec2) -> bool {
        let b = &self.before;
        b.space == space
            && b.boxes == self.boxes
            && b.measures == self.measures
            && b.parents
                .iter()
                .copied()
                .eq(self.links.iter().map(|l| l.parent))
    }

    /// Lays out every root in the given space. Returns false when last frame's result held.
    pub fn solve(&mut self, space: Vec2, text: &mut TextEngine) -> bool {
        if self.unchanged(space) {
            return false;
        }
        let n = self.links.len();
        self.placed.clear();
        self.placed.resize(n, Rect::ZERO);
        for c in &mut self.caches {
            c.clear();
        }
        self.caches
            .resize_with(n.max(self.caches.len()), Cache::new);
        self.hoisted
            .resize_with(n.max(self.hoisted.len()), Vec::new);
        self.grids.clear();
        self.grids.extend(
            self.boxes
                .iter()
                .map(|b| (b.flow == Flow::Grid).then(|| Box::new(grid_style(b)))),
        );
        let available = Size {
            width: AvailableSpace::Definite(space.x),
            height: AvailableSpace::Definite(space.y),
        };
        for i in 0..n {
            if self.links[i].parent == NONE {
                compute_root_layout(&mut Solver { tree: self, text }, NodeId::from(i), available);
            }
        }
        let Tree {
            links,
            boxes,
            measures,
            before,
            ..
        } = self;
        before.space = space;
        before.boxes.clone_from(boxes);
        before.measures.clone_from(measures);
        before.parents.clear();
        before.parents.extend(links.iter().map(|l| l.parent));
        true
    }

    /// How far the children of a node reach, padding included.
    pub fn content_size(&self, node: u32) -> Vec2 {
        let mut end = Vec2::ZERO;
        let mut child = self.links[node as usize].first;
        while child != NONE {
            let r = self.placed[child as usize];
            end = vec2(end.x.max(r.right()), end.y.max(r.bottom()));
            child = self.links[child as usize].next;
        }
        let pad = self.boxes[node as usize].pad;
        vec2(end.x + pad[2], end.y + pad[3])
    }
}

fn grid_style(b: &BoxStyle) -> Style {
    let track = |t: Track| match t {
        Track::Auto => auto(),
        Track::Px(v) => length(v),
        Track::Fr(v) => minmax(length(0.0), fr(v)),
    };
    let columns = match b.columns {
        Columns::None => Vec::new(),
        Columns::Tracks(t, n) => t[..n as usize]
            .iter()
            .map(|t| GridTemplateComponent::Single(track(*t)))
            .collect(),
        Columns::Fill(w) => vec![repeat("auto-fill", vec![minmax(length(w), fr(1.0))])],
    };
    Style {
        display: Display::Grid,
        overflow: b.overflow(),
        position: b.position(),
        size: CoreStyle::size(b),
        min_size: CoreStyle::min_size(b),
        max_size: CoreStyle::max_size(b),
        aspect_ratio: b.aspect,
        margin: CoreStyle::margin(b),
        padding: b.padding(),
        gap: FlexboxContainerStyle::gap(b),
        align_items: align_items(b.align),
        grid_template_columns: columns,
        ..Style::DEFAULT
    }
}

struct Solver<'a> {
    tree: &'a mut Tree,
    text: &'a mut TextEngine,
}

pub(crate) struct Children<'a> {
    links: &'a [Link],
    at: u32,
}

impl Iterator for Children<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        if self.at == NONE {
            return None;
        }
        let id = NodeId::from(self.at as usize);
        self.at = self.links[self.at as usize].next;
        Some(id)
    }
}

impl taffy::TraversePartialTree for Solver<'_> {
    type ChildIter<'a>
        = Children<'a>
    where
        Self: 'a;

    fn child_ids(&self, id: NodeId) -> Children<'_> {
        Children {
            links: &self.tree.links,
            at: self.tree.links[usize::from(id)].first,
        }
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.tree.links[usize::from(id)].count as usize
    }
    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        // taffy only asks for children it counted, so the walk ends inside the list.
        self.child_ids(id).nth(index).unwrap_or(id)
    }
}

impl taffy::LayoutPartialTree for Solver<'_> {
    type CustomIdent = String;
    type CoreContainerStyle<'a>
        = &'a BoxStyle
    where
        Self: 'a;

    fn get_core_container_style(&self, id: NodeId) -> &BoxStyle {
        &self.tree.boxes[usize::from(id)]
    }
    fn set_unrounded_layout(&mut self, id: NodeId, l: &Layout) {
        self.tree.placed[usize::from(id)] =
            rect(l.location.x, l.location.y, l.size.width, l.size.height);
    }
    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        compute_cached_layout(self, id, inputs, |s, id, inputs| {
            let i = usize::from(id);
            if s.tree.links[i].count == 0 {
                let Solver { tree, text } = s;
                let measure = tree.measures[i];
                return compute_leaf_layout(
                    inputs,
                    &tree.boxes[i],
                    |_, _| 0.0,
                    |known, space| measure_leaf(measure, known, space, text),
                );
            }
            let mut out = if s.tree.boxes[i].flow == Flow::Grid {
                compute_grid_layout(s, id, inputs)
            } else {
                compute_flexbox_layout(s, id, inputs)
            };
            if inputs.run_mode == taffy::RunMode::PerformLayout {
                compute_oof_layout(s, id, &mut out);
            }
            out
        })
    }
}

fn measure_leaf(
    m: Measure,
    known: Size<Option<f32>>,
    space: Size<AvailableSpace>,
    text: &mut TextEngine,
) -> Size<f32> {
    let natural = match m {
        Measure::None => Vec2::ZERO,
        Measure::Fixed(v) => v,
        Measure::Text { id, max_lines, cut } => {
            let (min, max) = text.widths(id);
            let width = known.width.unwrap_or(match space.width {
                AvailableSpace::MinContent => {
                    if cut {
                        0.0
                    } else {
                        min
                    }
                }
                AvailableSpace::MaxContent => max,
                AvailableSpace::Definite(w) => w.min(max).max(if cut { 0.0 } else { min }),
            });
            let size = text.measure(id, width, max_lines);
            vec2(width.min(max), size.y)
        }
    };
    Size {
        width: known.width.unwrap_or(natural.x),
        height: known.height.unwrap_or(natural.y),
    }
}

impl taffy::LayoutContainingBlock for Solver<'_> {
    type OofItemStyle<'a>
        = &'a BoxStyle
    where
        Self: 'a;

    fn get_oof_item_style(&self, id: NodeId) -> &BoxStyle {
        &self.tree.boxes[usize::from(id)]
    }
    fn clear_hoisted_children(&mut self, id: NodeId) {
        self.tree.hoisted[usize::from(id)].clear();
    }
    fn add_hoisted_children(&mut self, id: NodeId, hoisted: &[NodeId]) {
        self.tree.hoisted[usize::from(id)].extend_from_slice(hoisted);
    }
}

impl CacheTree for Solver<'_> {
    fn cache_get(&self, id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        self.tree.caches[usize::from(id)].get(inputs)
    }
    fn cache_store(&mut self, id: NodeId, inputs: &LayoutInput, out: LayoutOutput) {
        self.tree.caches[usize::from(id)].store(inputs, out);
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.tree.caches[usize::from(id)].clear();
    }
}

impl taffy::LayoutFlexboxContainer for Solver<'_> {
    type FlexboxContainerStyle<'a>
        = &'a BoxStyle
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a BoxStyle
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: NodeId) -> &BoxStyle {
        &self.tree.boxes[usize::from(id)]
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &BoxStyle {
        &self.tree.boxes[usize::from(id)]
    }
}

impl taffy::LayoutGridContainer for Solver<'_> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a BoxStyle
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        // Only grid nodes reach this, and `solve` made a style for each of them.
        self.tree.grids[usize::from(id)]
            .as_deref()
            .unwrap_or(&self.tree.no_grid)
    }
    fn get_grid_child_style(&self, id: NodeId) -> &BoxStyle {
        &self.tree.boxes[usize::from(id)]
    }
}
