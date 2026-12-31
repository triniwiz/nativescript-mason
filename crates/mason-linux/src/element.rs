//! `MasonElement`: the GTK widget behind every Mason element; the layout root computes the tree.

use crate::engine::{self, mason, StyleView};
use crate::{
    css::CssState, events::Listeners, image::ImageState, input::InputState, order, paint,
    positioning::{self, StandIn}, text::TextState,
};
use gtk::glib::translate::*;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk};
use mason_core::style::{DisplayMode, StateKeys, StyleKeys};
use mason_core::{AvailableSpace, Id, NodeRef, Size};
use std::cell::{Cell, RefCell};

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    View = 0,
    Text = 1,
    Image = 2,
    Button = 3,
    Li = 4,
    Br = 5,
    List = 6,
    Input = 7,
    TextArea = 8,
}

impl Kind {
    pub fn from_i32(v: i32) -> Kind {
        match v {
            1 => Kind::Text,
            2 => Kind::Image,
            3 => Kind::Button,
            4 => Kind::Li,
            5 => Kind::Br,
            6 => Kind::List,
            7 => Kind::Input,
            8 => Kind::TextArea,
            _ => Kind::View,
        }
    }

    pub fn is_text(self) -> bool {
        matches!(self, Kind::Text | Kind::Button)
    }
}

/// `<details>` / `<summary>` roles, as View.Role on Windows.
pub const ROLE_DETAILS: i32 = 1;
pub const ROLE_SUMMARY: i32 = 2;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Element {
        pub kind: Cell<Kind>,
        pub node: RefCell<Option<NodeRef>>,
        pub children_dirty: Cell<bool>,
        /// Size the last root compute ran at.
        pub computed_for: Cell<(f32, f32)>,
        pub role: Cell<i32>,
        pub open: Cell<bool>,
        pub css: RefCell<CssState>,
        pub text: RefCell<Option<TextState>>,
        pub image: RefCell<Option<ImageState>>,
        pub input: RefCell<Option<InputState>>,
        pub listeners: RefCell<Listeners>,
        pub list_ordered: Cell<bool>,
        pub scroll: RefCell<Option<crate::scroll::ScrollState>>,
        /// The number of the last scroll animation, and whether it runs.
        pub motion: Cell<(u32, bool)>,
        /// Counts the steps that put off settling on a snap position, and whether one still does.
        pub idle: Cell<(u32, bool)>,
        /// Where the element stood when a mouse wheel started to move it.
        pub wheel_start: Cell<Option<(f64, f64)>>,
        /// Size of the last allocation, and whether a `mason:layout` is queued for it.
        pub allocated: Cell<(i32, i32)>,
        pub layout_pending: Cell<bool>,
        /// CSS `pointer-events`: 1 (`none`) leaves the element itself out of hit testing.
        pub pointer_events: Cell<i32>,
        /// Axes `touch-action` keeps drags from scrolling: 1 is x, 2 is y.
        pub fixed_axes: Cell<u8>,
        pub content: RefCell<crate::content::Content>,
        /// The element this one is a child of, and what its grouping last read from this style.
        pub container: glib::WeakRef<super::Element>,
        pub signature: Cell<u8>,
        /// An inline text laid out as a block because it is a flex or grid item.
        pub blockified: Cell<bool>,
        pub itemized: Cell<bool>,
        pub focus: crate::focus::FocusState,
        pub aria: crate::aria::AriaState,
        pub hover: crate::hover::HoverState,
        pub selection: crate::selection::SelectState,
        pub viewport: crate::viewport::ViewportState,
        pub position: crate::positioning::PositionState,
        /// The children in document order, while they are held in another one.
        pub order: RefCell<Vec<glib::WeakRef<gtk::Widget>>>,
        /// The `z-index` its parent was last told of.
        pub stacking: crate::stacking::StackingState,
        pub space: crate::space::SpaceState,
        /// A root GTK measured since it was allocated: the layout is the measure's.
        pub measured: Cell<bool>,
        /// The window height a root scroller was last laid out for.
        pub page: Cell<f32>,
        /// The 1-based position a recycling list gives its row; 0 counts the items before it.
        pub list_position: Cell<i32>,
    }

    #[cfg_attr(not(target_env = "ohos"), glib::object_subclass)]
    impl ObjectSubclass for Element {
        const NAME: &'static str = "MasonElement";
        type Type = super::Element;
        type ParentType = gtk::Widget;

        #[cfg(not(target_env = "ohos"))]
        fn class_init(class: &mut Self::Class) {
            class.set_accessible_role(gtk::AccessibleRole::Generic);
            class.install_action("element.click", None, |el, _, _| crate::focus::activate(el));
        }
    }

    impl ObjectImpl for Element {
        fn dispose(&self) {
            let obj = self.obj();
            if let Some(input) = self.input.borrow_mut().take() {
                input.dispose();
            }
            self.content.take();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
            if let Some(node) = self.node.borrow_mut().take() {
                mason().set_measure(node.id(), None, std::ptr::null_mut());
            }
        }
    }

    impl WidgetImpl for Element {
        fn map(&self) {
            self.parent_map();
            crate::aria::mapped(&self.obj());
        }

        fn root(&self) {
            self.parent_root();
            let obj = self.obj();
            if !obj.parent().is_some_and(|p| p.is::<super::Element>()) {
                crate::focus::attach(&obj);
            }
            crate::stacking::rooted(&obj);
        }

        fn unroot(&self) {
            crate::selection::removed(&self.obj());
            self.parent_unroot();
        }

        fn focus(&self, direction: gtk::DirectionType) -> bool {
            crate::focus::move_focus(&self.obj(), direction)
        }

        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let natural = self.obj().measure_natural(orientation, for_size);
            (0, natural.ceil().max(0.0) as i32, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            #[cfg(target_env = "ohos")]
            let (w, h) = obj.exact_size();
            #[cfg(not(target_env = "ohos"))]
            let (w, h) = (width as f32, height as f32);
            obj.allocate_children(w, h);
            crate::events::notify_layout(&obj, width, height);
        }

        // GTK picks children before asking the parent, so a pointer-events: none element's
        // children are still hit.
        fn contains(&self, x: f64, y: f64) -> bool {
            let (x, y) = crate::space::picked_point(&self.obj(), x, y);
            self.pointer_events.get() != 1
                && !self.obj().is_contents()
                && !self.obj().is_table_track()
                && self.parent_contains(x, y)
                && crate::mask::clip_contains(&self.obj(), x, y)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            super::Element::settle_measured();
            paint::snapshot_element(&self.obj(), snapshot);
        }
    }
}

glib::wrapper! {
    pub struct Element(ObjectSubclass<imp::Element>)
        @extends gtk::Widget,
        @implements gtk::Buildable, gtk::ConstraintTarget;
}

const LEAF_KEY: &str = "mason-leaf";

impl Element {
    pub fn new(kind: Kind) -> Element {
        let obj: Element = glib::Object::new();
        let imp = obj.imp();
        imp.kind.set(kind);
        let engine = mason();
        let node = match kind {
            Kind::Text => engine.create_text_node(),
            Kind::Button => engine.create_button_node(),
            Kind::Image => engine.create_image_node(),
            Kind::Li => engine.create_list_item_node(),
            Kind::Br => engine.create_line_break_node(),
            _ => engine.create_node(),
        };
        imp.node.replace(Some(node));
        obj.set_overflow(gtk::Overflow::Visible);
        match kind {
            Kind::Text | Kind::Button => crate::text::init(&obj, kind == Kind::Button),
            Kind::Image => crate::image::init(&obj),
            Kind::Input | Kind::TextArea => crate::input::init(&obj, kind == Kind::TextArea),
            _ => {}
        }
        crate::focus::sync(&obj);
        if kind != Kind::View {
            crate::aria::apply_role(&obj);
        }
        obj
    }

    pub fn kind(&self) -> Kind {
        self.imp().kind.get()
    }

    /// A text element as a flex, grid or grid-lanes container lays its children out as items, not inline.
    pub fn lays_out_children(&self) -> bool {
        !self.kind().is_text() || self.imp().itemized.get()
    }

    /// A text holding a container's own runs: part of the container, not an element.
    pub fn is_anonymous(&self) -> bool {
        self.text_state().as_ref().is_some_and(|t| t.is_anonymous)
    }

    pub fn node(&self) -> NodeRef {
        self.imp()
            .node
            .borrow()
            .clone()
            .expect("disposed Mason element")
    }

    pub fn try_node(&self) -> Option<NodeRef> {
        self.imp().node.borrow().clone()
    }

    /// The node's id without cloning the `NodeRef` (and its Arcs), for per-frame reads.
    pub fn node_id(&self) -> Option<Id> {
        self.imp().node.borrow().as_ref().map(NodeRef::id)
    }

    // Measure, allocate and paint call this per element; borrowing skips the NodeRef's Arc clones.
    pub fn style(&self) -> StyleView<'static> {
        StyleView(self.imp().node.borrow().as_ref().map_or(&[][..], engine::style))
    }

    pub fn from_widget(widget: &gtk::Widget) -> Option<Element> {
        widget.downcast_ref::<Element>().cloned()
    }

    /// The element for a raw widget pointer handed over by JS.
    pub unsafe fn from_ptr(ptr: *mut gtk::ffi::GtkWidget) -> Option<Element> {
        if ptr.is_null() {
            return None;
        }
        let widget: gtk::Widget = from_glib_none(ptr);
        widget.downcast::<Element>().ok()
    }

    /// The nearest Mason element above this widget.
    pub fn pointer_events(&self) -> i32 {
        self.imp().pointer_events.get()
    }

    /// `display: contents`: no box, so nothing of its own is drawn or hit.
    pub fn is_contents(&self) -> bool {
        !self.kind().is_text() && self.style().i8(StyleKeys::DISPLAY_MODE) == mason_core::style::DISPLAY_MODE_CONTENTS
    }

    /// A row, a row group or a column of a table: a click there is the cell's, or the table's between them.
    pub fn is_table_track(&self) -> bool {
        use mason_core::style::{TABLE_PART_CAPTION, TABLE_PART_CELL, TABLE_PART_TABLE};
        let part = self.style().i8(StyleKeys::TABLE_PART);
        part > TABLE_PART_TABLE && part != TABLE_PART_CELL && part != TABLE_PART_CAPTION
    }

    /// Where a table's row or column paints its background; see `Mason::table_backdrop`.
    pub fn table_backdrop(&self) -> Option<Vec<graphene::Rect>> {
        if self.style().i8(StyleKeys::TABLE_PART) <= mason_core::style::TABLE_PART_TABLE {
            return None;
        }
        let cells = engine::mason().table_backdrop(self.node_id()?)?;
        Some(cells.iter().map(|[x, y, w, h]| graphene::Rect::new(*x, *y, *w, *h)).collect())
    }

    pub fn fixed_axes(&self) -> u8 {
        self.imp().fixed_axes.get()
    }

    #[cfg(any(target_env = "ohos", test))]
    pub fn set_touch_action(&self, flags: i32) {
        self.imp().fixed_axes.set(!flags as u8 & 3);
    }

    pub fn set_pointer_events(&self, value: i32) {
        self.imp().pointer_events.set(value);
    }

    pub fn mason_parent(widget: &gtk::Widget) -> Option<Element> {
        let mut cur = positioning::parent_of(widget);
        while let Some(w) = cur {
            if let Ok(el) = w.clone().downcast::<Element>() {
                return Some(el);
            }
            cur = positioning::parent_of(&w);
        }
        None
    }

    pub fn is_layout_root(&self) -> bool {
        self.imp().node.borrow().as_ref().map_or(true, engine::is_root)
    }

    pub fn css(&self) -> std::cell::RefMut<'_, CssState> {
        self.imp().css.borrow_mut()
    }

    pub fn css_ref(&self) -> std::cell::Ref<'_, CssState> {
        self.imp().css.borrow()
    }

    pub fn text_state(&self) -> std::cell::Ref<'_, Option<TextState>> {
        self.imp().text.borrow()
    }

    pub fn text_state_mut(&self) -> std::cell::RefMut<'_, Option<TextState>> {
        self.imp().text.borrow_mut()
    }

    pub fn image_state(&self) -> std::cell::Ref<'_, Option<ImageState>> {
        self.imp().image.borrow()
    }

    pub fn image_state_mut(&self) -> std::cell::RefMut<'_, Option<ImageState>> {
        self.imp().image.borrow_mut()
    }

    /// An input, text area, select or button.
    pub fn is_control(&self) -> bool {
        self.input_state().is_some() || self.text_state().as_ref().is_some_and(|s| s.is_button)
    }

    /// A button keeps its own text color over an inherited one.
    pub fn is_button(&self) -> bool {
        use crate::input::{BUTTON, RESET, SUBMIT};
        self.input_state().as_ref().is_some_and(|s| matches!(s.kind.get(), BUTTON | SUBMIT | RESET))
            || self.text_state().as_ref().is_some_and(|s| s.is_button)
    }

    pub fn input_state(&self) -> std::cell::Ref<'_, Option<InputState>> {
        self.imp().input.borrow()
    }

    pub fn input_state_mut(&self) -> std::cell::RefMut<'_, Option<InputState>> {
        self.imp().input.borrow_mut()
    }

    pub fn motion(&self) -> (u32, bool) {
        self.imp().motion.get()
    }

    pub fn set_motion(&self, turn: u32, running: bool) {
        self.imp().motion.set((turn, running));
    }

    pub fn idle(&self) -> (u32, bool) {
        self.imp().idle.get()
    }

    pub fn set_idle(&self, turn: u32, waiting: bool) {
        self.imp().idle.set((turn, waiting));
    }

    pub fn wheel_start(&self) -> Option<(f64, f64)> {
        self.imp().wheel_start.get()
    }

    pub fn set_wheel_start(&self, at: Option<(f64, f64)>) {
        self.imp().wheel_start.set(at);
    }

    pub fn scroll_state(&self) -> std::cell::Ref<'_, Option<crate::scroll::ScrollState>> {
        self.imp().scroll.borrow()
    }

    pub fn scroll_state_mut(&self) -> std::cell::RefMut<'_, Option<crate::scroll::ScrollState>> {
        self.imp().scroll.borrow_mut()
    }

    pub fn listeners(&self) -> std::cell::RefMut<'_, Listeners> {
        self.imp().listeners.borrow_mut()
    }

    pub fn role(&self) -> i32 {
        self.imp().role.get()
    }

    pub fn set_role(&self, role: i32) {
        self.imp().role.set(role);
        crate::details::role_changed(self);
    }

    pub fn open(&self) -> bool {
        self.imp().open.get()
    }

    pub fn set_open(&self, open: bool) {
        if self.imp().open.replace(open) != open {
            crate::details::open_changed(self);
        }
    }

    pub fn set_list_ordered(&self, ordered: bool) {
        self.imp().list_ordered.set(ordered);
    }

    pub fn list_ordered(&self) -> bool {
        self.imp().list_ordered.get()
    }

    pub fn list_position(&self) -> &Cell<i32> {
        &self.imp().list_position
    }

    /// The Mason node a GTK child stands for: an element's own, or a leaf measured through GTK
    /// (or JS, for NativeScript views) for any other widget.
    pub fn child_node(child: &gtk::Widget) -> NodeRef {
        if let Some(el) = child.downcast_ref::<Element>() {
            return el.node();
        }
        if let Some(scrolled) = scroll_content(child) {
            return scrolled.node();
        }
        if let Some(fixed) = child.downcast_ref::<StandIn>().and_then(StandIn::widget) {
            return Element::child_node(&fixed);
        }
        foreign_leaf(child)
    }

    pub fn mark_children_dirty(&self) {
        self.imp().children_dirty.set(true);
        self.invalidate_layout();
    }

    /// Mirrors visible GTK children into the node's children.
    pub fn sync_children(&self) {
        if !self.imp().children_dirty.replace(false) {
            return;
        }
        let Some(node) = self.try_node() else { return };
        let mut ids = Vec::new();
        // The boxes in a text are GTK children too: it lays out all but the out-of-flow ones.
        let in_text = !self.lays_out_children();
        for c in order::children(self.upcast_ref()) {
            if c.is_visible()
                && !is_chrome(&c)
                && (!in_text || crate::content::is_out_of_flow(&positioning::placed(&c)))
                && !positioning::is_laid_out_by_host(&c)
            {
                ids.push(Element::child_node(&c).id());
            }
        }
        ids.extend(positioning::lifted_in_lines(self).iter().map(|c| Element::child_node(c).id()));
        let engine = mason();
        if !engine.is_children_same(node.id(), &ids) {
            engine.set_children(node.id(), &ids);
        }
    }

    /// Syncs children of every element in this subtree that changed.
    fn sync_tree(widget: &gtk::Widget) {
        if let Some(el) = widget.downcast_ref::<Element>() {
            el.sync_children();
        }
        for c in order::children(widget) {
            Element::sync_tree(&c);
        }
    }

    pub fn insert_child(&self, child: &gtk::Widget, index: i32) {
        order::restore(self);
        let target: gtk::Widget = self.clone().upcast();
        if child.parent().as_ref() == Some(&target) {
            child.unparent();
        } else {
            Element::release_widget(child);
        }
        let mut sibling = self.first_child();
        let mut i = 0;
        while let Some(s) = sibling.clone() {
            if is_internal(&s) {
                sibling = s.next_sibling();
                continue;
            }
            if index >= 0 && i == index {
                break;
            }
            i += 1;
            sibling = s.next_sibling();
        }
        match sibling {
            Some(s) if index >= 0 => child.insert_before(self, Some(&s)),
            _ => {
                // after the last child that isn't internal chrome
                let last = last_regular_child(self);
                child.insert_after(self, last.as_ref());
            }
        }
        if let Some(el) = child.downcast_ref::<Element>() {
            el.invalidate_layout();
        }
        self.mark_children_dirty();
        crate::details::child_added(self);
    }

    pub fn release_widget(child: &gtk::Widget) {
        match child.parent().map(|p| p.downcast::<Element>()) {
            Some(Ok(parent)) => parent.remove_child(child),
            Some(Err(_)) => child.unparent(),
            None => {}
        }
    }

    pub fn remove_child(&self, child: &gtk::Widget) {
        let target: gtk::Widget = self.clone().upcast();
        if child.parent().as_ref() != Some(&target) {
            return;
        }
        child.unparent();
        if let Some(node) = self.try_node() {
            let child_node = Element::child_node(child);
            mason().remove_child(node.id(), child_node.id());
        }
        self.mark_children_dirty();
    }

    /// Marks the node dirty and asks GTK to lay out again from the topmost element.
    pub fn invalidate_layout(&self) {
        if let Some(node) = self.try_node() {
            mason().mark_dirty(node.id());
        }
        self.queue_resize();
        let mut cur = Element::mason_parent(self.upcast_ref());
        while let Some(p) = cur {
            p.queue_resize();
            // A box in a text is laid out by the paragraph, outside the text's own tree.
            if !p.lays_out_children() {
                if let Some(state) = p.text_state().as_ref() {
                    state.dirty.set(true);
                }
                if let Some(node) = p.try_node() {
                    mason().mark_dirty(node.id());
                }
            }
            cur = Element::mason_parent(p.upcast_ref());
        }
    }

    /// Computes the tree under this root for the given space.
    pub fn compute(&self, width: AvailableSpace, height: AvailableSpace) {
        crate::content::flush();
        let Some(node) = self.try_node() else { return };
        Element::sync_tree(self.upcast_ref());
        mason().compute_size(node.id(), Size { width, height });
        let layout = engine::layout(node.id());
        self.imp()
            .computed_for
            .set((layout.size.width, layout.size.height));
    }

    /// Computes a root. One whose width is settled by what it's in fills it, whatever its display is.
    fn compute_root(&self, width: AvailableSpace, height: AvailableSpace, fills: bool) {
        if let Some(node) = self.try_node() {
            let in_text = Element::mason_parent(self.upcast_ref()).is_some_and(|p| !p.lays_out_children());
            // Inline-level boxes (inline-block, inline-flex) stay as wide as their content.
            let mut inline = false;
            mason().with_style(node.id(), |s| inline = s.display_mode() == DisplayMode::Box);
            mason().set_stretch_root(node.id(), fills && !in_text && !inline);
        }
        self.compute(width, height);
    }

    /// The window a root is scrolled in.
    fn page_height(&self) -> Option<f32> {
        let page = self.parent().and_downcast::<gtk::Viewport>()?.height();
        (page > 0 && self.is_layout_root()).then_some(page as f32)
    }

    fn note_measured(&self) {
        if !self.imp().measured.replace(true) {
            MEASURED.with(|m| m.borrow_mut().push(self.downgrade()));
        }
    }

    /// Lays out again the roots GTK measured without allocating them after.
    pub fn settle_measured() {
        if MEASURED.with(|m| m.borrow().is_empty()) {
            return;
        }
        for root in MEASURED.with(|m| std::mem::take(&mut *m.borrow_mut())).iter().filter_map(glib::WeakRef::upgrade) {
            if root.imp().measured.get() && root.width() > 0 && root.is_layout_root() {
                root.compute_if_needed(root.width() as f32, root.height() as f32);
            }
        }
    }

    fn compute_if_needed(&self, width: f32, height: f32) {
        let Some(node) = self.try_node() else { return };
        let stale = self.imp().measured.replace(false) || mason().dirty(node.id());
        if let Some(page) = self.page_height() {
            let cw = self.imp().computed_for.get().0;
            if stale || (cw - width).abs() > 0.5 || self.imp().page.get() != page {
                self.compute_root(AvailableSpace::Definite(width), AvailableSpace::Definite(page), true);
                self.imp().page.set(page);
            }
            return;
        }
        let (cw, ch) = self.imp().computed_for.get();
        if stale || (cw - width).abs() > 0.5 || (ch - height).abs() > 0.5 {
            self.compute_root(
                AvailableSpace::Definite(width),
                AvailableSpace::Definite(height),
                true,
            );
        }
    }

    /// Lays out and scrolls now what is pending above and in this element, as geometry reads do on the web.
    pub fn flush_layout(&self) {
        crate::content::flush();
        Element::settle_measured();
        let mut above: Vec<Element> = std::iter::successors(Some(self.clone()), |el| Element::mason_parent(el.upcast_ref())).collect();
        above.reverse();
        for el in above {
            if el.width() == 0 || !el.is_mapped() {
                continue;
            }
            let moved = el.scroll_state().as_ref().is_some_and(|s| s.moved.get());
            let dirty = el.is_layout_root() && el.node_id().is_some_and(|id| mason().dirty(id));
            if moved || dirty || el.imp().position.stale.get() {
                el.allocate_children(el.width() as f32, el.height() as f32);
            }
        }
    }

    /// Whether this element or one around it is `display: none`.
    pub fn is_undisplayed(&self) -> bool {
        std::iter::successors(Some(self.clone()), |el| Element::mason_parent(el.upcast_ref())).any(|el| el.style().u8(StyleKeys::DISPLAY) == 0)
    }

    /// Size of this element's border box from the last layout.
    pub fn layout_size(&self) -> (f32, f32) {
        self.node_id().map_or((0.0, 0.0), |id| {
            let l = engine::layout(id);
            (l.size.width, l.size.height)
        })
    }

    /// Border box grown to hold the scrollable overflow.
    pub fn scroll_extent(&self) -> (f32, f32) {
        let Some(id) = self.node_id() else {
            return (0.0, 0.0);
        };
        let l = engine::layout(id);
        let o = l.scrollable_overflow_rect;
        // the overflow rect starts at the padding box corner and includes the end padding
        let w = l.border.left + o.right() + l.border.right;
        let h = l.border.top + o.bottom() + l.border.bottom;
        (l.size.width.max(w), l.size.height.max(h))
    }

    fn measure_natural(&self, orientation: gtk::Orientation, for_size: i32) -> f32 {
        if !self.is_layout_root() {
            let (w, h) = if self.parent().is_some_and(|p| p.is::<gtk::Viewport>()) {
                // Less than a pixel over isn't something to scroll to.
                let (w, h) = self.scroll_extent();
                let (bw, bh) = self.layout_size();
                let fit = |extent: f32, own: f32| if extent - own < 1.0 { own.floor() } else { extent };
                (fit(w, bw), fit(h, bh))
            } else {
                self.layout_size()
            };
            return if orientation == gtk::Orientation::Horizontal {
                w
            } else {
                h
            };
        }
        // A root sized by GTK (a scroller's viewport, a plain GTK container).
        self.note_measured();
        let scrolled = self.parent().is_some_and(|p| p.is::<gtk::Viewport>());
        if orientation == gtk::Orientation::Horizontal {
            self.compute_root(AvailableSpace::MaxContent, AvailableSpace::MaxContent, true);
            self.layout_size().0
        } else {
            let width = if for_size >= 0 {
                AvailableSpace::Definite(for_size as f32)
            } else {
                AvailableSpace::MaxContent
            };
            // fixed boxes and percentages in a scroller are of the part in sight
            let page = self.page_height();
            self.imp().page.set(page.unwrap_or(0.0));
            self.compute_root(width, page.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite), true);
            // a scroller's content reports everything it can scroll to
            if scrolled {
                self.scroll_extent().1
            } else {
                self.layout_size().1
            }
        }
    }

    /// Measures a root for NativeScript's measure specs; returns the border box size.
    pub fn measure_specs(&self, width_spec: i32, height_spec: i32) -> (f32, f32) {
        fn space(spec: i32) -> (AvailableSpace, Option<f32>) {
            let mode = (spec as u32) >> 30;
            let size = (spec & 0x3fff_ffff) as f32 / core_px();
            match mode {
                1 => (AvailableSpace::Definite(size), Some(size)),
                2 => (AvailableSpace::Definite(size), None),
                _ => (AvailableSpace::MaxContent, None),
            }
        }
        let (w, exact_w) = space(width_spec);
        let (h, exact_h) = space(height_spec);
        if self.is_layout_root() {
            self.compute_root(w, h, exact_w.is_some());
        }
        let (lw, lh) = self.layout_size();
        (exact_w.unwrap_or(lw) * core_px(), exact_h.unwrap_or(lh) * core_px())
    }

    fn allocate_children(&self, width: f32, height: f32) {
        if self.is_layout_root() {
            self.compute_if_needed(width, height);
        } else {
            Element::settle_measured();
        }
        match self.kind() {
            Kind::Text | Kind::Button => crate::text::allocate(self, width, height),
            Kind::Input | Kind::TextArea => crate::input::allocate(self, width, height),
            _ => {}
        }
        let in_text = !self.lays_out_children();
        if in_text && !matches!(self.kind(), Kind::Text | Kind::Button) {
            return;
        }
        crate::scroll::sync(self);
        if crate::scroll::window_of(self).is_some() {
            crate::scroll::keep_window_place(self);
            crate::scroll::snap_after_layout(self);
        }
        let (ox, oy) = crate::scroll::offset(self);
        if let Some(s) = self.scroll_state().as_ref() {
            s.moved.set(false);
        }
        // children wholly outside a clipping box can't be hit
        let viewport = self.overflow_clips().then(|| {
            let [t, r, b, l] = crate::paint::BoxGeometry::of(self).border;
            graphene::Rect::new(l, t, (width - l - r).max(0.0), (height - t - b).max(0.0))
        });
        self.imp().position.stale.set(false);
        positioning::restick(self);
        let mut stacked = !self.imp().order.borrow().is_empty();
        let mut child = self.first_child();
        while let Some(c) = child {
            child = c.next_sibling();
            if c.is::<StandIn>() {
                allocate_widget(&c, 0.0, 0.0, 0.0, 0.0, None);
                continue;
            }
            let lifted = positioning::is_lifted(&c);
            if !c.is_visible()
                || (!lifted && is_internal(&c))
                || (!lifted && in_text && !crate::content::is_out_of_flow(&c))
            {
                stacked |= !is_internal(&c) && order::key(&c) != order::PLAIN;
                continue;
            }
            let node = Element::child_node(&c);
            let mut l = engine::layout(node.id());
            if lifted {
                c.set_child_visible(positioning::is_shown(&c));
                (l.location.x, l.location.y) = positioning::lifted_at(self, &c, (l.location.x, l.location.y));
            } else {
                let (dx, dy) = positioning::stick(&c, (l.location.x, l.location.y));
                l.location.x += dx - ox;
                l.location.y += dy - oy;
            }
            let placed = crate::space::place(self, &c, &l);
            stacked |= order::key(&c) != order::PLAIN || crate::space::depth(&c) != 0;
            let is_hidden = crate::space::is_hidden(&c);
            if let (Some(view), true) = (&viewport, c.is::<Element>()) {
                let frame =
                    graphene::Rect::new(l.location.x, l.location.y, l.size.width, l.size.height);
                c.set_can_target(!is_hidden && frame.intersection(view).is_some());
            } else if c.is::<Element>() && c.can_target() == is_hidden {
                c.set_can_target(!is_hidden);
            }
            let transform = placed.or_else(|| {
                c.downcast_ref::<Element>()
                    .and_then(|el| el.css_ref().transform(l.size.width, l.size.height))
            });
            if !c.is::<Element>() {
                // NativeScript lays its own views out in the frame Mason gave them
                if let Some(cb) = FOREIGN_LAYOUT.with(|f| f.get()) {
                    cb(
                        c.as_ptr(),
                        l.location.x * core_px(),
                        l.location.y * core_px(),
                        l.size.width * core_px(),
                        l.size.height * core_px(),
                    );
                }
            }
            if mason().moves_children(node.id()) {
                c.queue_allocate();
            }
            allocate_widget(
                &c,
                l.location.x,
                l.location.y,
                l.size.width,
                l.size.height,
                transform,
            );
        }
        if stacked {
            order::arrange(self);
        }
        if !self.parent().is_some_and(|p| p.is::<Element>()) {
            crate::stacking::check();
        }
    }

    pub fn content_box(&self) -> graphene::Rect {
        let Some(node) = self.try_node() else {
            return graphene::Rect::zero();
        };
        let l = engine::layout(node.id());
        let x = l.border.left + l.padding.left;
        let y = l.border.top + l.padding.top;
        graphene::Rect::new(
            x,
            y,
            (l.size.width - x - l.border.right - l.padding.right).max(0.0),
            (l.size.height - y - l.border.bottom - l.padding.bottom).max(0.0),
        )
    }

    pub fn style_synced(&self, dirty: u128) {
        crate::details::style_synced(self, dirty);
        let is_text = self.kind().is_text();
        if is_text {
            crate::text::style_changed(self, dirty);
        }
        crate::content::style_synced(self, dirty);
        if let Some(input) = self.input_state().as_ref() {
            input.style_changed(self);
        }
        if dirty & LAYOUT_KEYS != 0 {
            // `text::style_changed` already invalidated the text's layout host above.
            if !is_text {
                self.invalidate_layout();
            }
            #[cfg(target_env = "ohos")]
            self.queue_draw_when_placed();
        }
        self.queue_draw();
        if dirty & (StateKeys::SPACE_3D.bits() | StateKeys::TRANSFORM_ORIGIN.bits()) != 0 {
            crate::space::style_changed(self);
        }
        crate::stacking::style_changed(self);
        if let Some(p) = self.parent() {
            // the parent paints its texts, and the outlines of its children
            if p.downcast_ref::<Element>()
                .is_some_and(|e| e.kind().is_text() || dirty & StateKeys::OUTLINE.bits() != 0)
            {
                p.queue_draw();
            }
        }
    }

    pub fn overflow_clips(&self) -> bool {
        let s = self.style();
        s.u8(StyleKeys::OVERFLOW_X) != 0 || s.u8(StyleKeys::OVERFLOW_Y) != 0
    }
}

/// StateKeys bits that change layout (Windows' kLayoutKeys).
pub const LAYOUT_KEYS: u128 = {
    const fn range(first: u32, last: u32) -> u128 {
        let mut m = 0u128;
        let mut i = first;
        while i <= last {
            m |= 1u128 << i;
            i += 1;
        }
        m
    }
    range(0, 39)
        | range(43, 44)
        | range(47, 49)
        | range(53, 54)
        | range(56, 61)
        | range(63, 66)
        | range(69, 71)
        | range(73, 75)
        | range(77, 127)
};

pub fn dirty_mask(d0: i32, d1: i32, d2: i32, d3: i32) -> u128 {
    (d0 as u32 as u128)
        | ((d1 as u32 as u128) << 32)
        | ((d2 as u32 as u128) << 64)
        | ((d3 as u32 as u128) << 96)
}

/// Chrome a widget owns (an input's entry, a text's link overlay): never a Mason child.
pub fn is_chrome(widget: &gtk::Widget) -> bool {
    unsafe { widget.data::<bool>("mason-internal").is_some() }
}

/// Chrome, or a fixed box of an element further in: no child of the element that holds it.
pub fn is_internal(widget: &gtk::Widget) -> bool {
    is_chrome(widget) || positioning::is_lifted(widget)
}

pub fn mark_internal(widget: &gtk::Widget) {
    unsafe { widget.set_data("mason-internal", true) };
}

fn last_regular_child(el: &Element) -> Option<gtk::Widget> {
    let mut last = None;
    let mut child = el.first_child();
    while let Some(c) = child {
        if !is_internal(&c) {
            last = Some(c.clone());
        }
        child = c.next_sibling();
    }
    last
}

/// A GtkScrolledWindow around a Mason element (a scroll element): the element's node stands in
/// for the scroller in its parent's tree.
pub fn scroll_content(widget: &gtk::Widget) -> Option<Element> {
    let scrolled = widget.downcast_ref::<gtk::ScrolledWindow>()?;
    let child = scrolled.child()?;
    if let Ok(el) = child.clone().downcast::<Element>() {
        return Some(el);
    }
    child
        .downcast::<gtk::Viewport>()
        .ok()?
        .child()?
        .downcast::<Element>()
        .ok()
}

/// The element a child is, or that a GtkScrolledWindow in its place scrolls.
pub fn element_of(widget: &gtk::Widget) -> Option<Element> {
    Element::from_widget(widget).or_else(|| scroll_content(widget))
}

/// Core's pixels in a CSS pixel.
fn core_px() -> f32 {
    #[cfg(target_env = "ohos")]
    return gtk::platform::density();
    #[cfg(not(target_env = "ohos"))]
    1.0
}

#[cfg(target_env = "ohos")]
pub fn allocate_widget(child: &gtk::Widget, x: f32, y: f32, w: f32, h: f32, transform: Option<gsk::Transform>) {
    let at = gsk::Transform::new().translate(&graphene::Point::new(x, y));
    let at = transform.map_or_else(|| at.clone(), |t| at.transform(Some(&t)));
    child.allocate_exact(w.max(0.0), h.max(0.0), at);
}

#[cfg(not(target_env = "ohos"))]
pub fn allocate_widget(
    child: &gtk::Widget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    transform: Option<gsk::Transform>,
) {
    // GTK wants a measure before every allocation, and at least the minimum size.
    let (min_w, ..) = child.measure(gtk::Orientation::Horizontal, -1);
    let width = (w.round() as i32).max(min_w).max(0);
    let (min_h, ..) = child.measure(gtk::Orientation::Vertical, width);
    let height = (h.round() as i32).max(min_h).max(0);
    let mut t = gsk::Transform::new().translate(&graphene::Point::new(x, y));
    if let Some(extra) = transform {
        t = t.transform(Some(&extra));
    }
    child.allocate(width, height, -1, Some(t));
}

pub type ForeignMeasure = extern "C" fn(*mut gtk::ffi::GtkWidget, f32, f32, f32, f32) -> bool;
pub type ForeignLayout = extern "C" fn(*mut gtk::ffi::GtkWidget, f32, f32, f32, f32);

thread_local! {
    static MEASURED: RefCell<Vec<glib::WeakRef<Element>>> = const { RefCell::new(Vec::new()) };
    static FOREIGN_MEASURE: Cell<Option<ForeignMeasure>> = const { Cell::new(None) };
    static FOREIGN_LAYOUT: Cell<Option<ForeignLayout>> = const { Cell::new(None) };
    pub static SCRATCH: RefCell<[f32; 16]> = const { RefCell::new([0.0; 16]) };
}

pub fn set_foreign_measure(cb: Option<ForeignMeasure>) {
    FOREIGN_MEASURE.with(|c| c.set(cb));
}

pub fn set_foreign_layout(cb: Option<ForeignLayout>) {
    FOREIGN_LAYOUT.with(|c| c.set(cb));
}

/// The scratch floats JS reads results from and writes measure answers into.
pub fn scratch_ptr() -> *mut f32 {
    SCRATCH.with(|s| s.as_ptr() as *mut f32)
}

extern "C" fn foreign_measure(
    data: *const std::ffi::c_void,
    kw: f32,
    kh: f32,
    aw: f32,
    ah: f32,
) -> i64 {
    let widget: gtk::Widget = unsafe { from_glib_none(data as *mut gtk::ffi::GtkWidget) };
    if !kw.is_nan() && !kh.is_nan() {
        return engine::pack(kw, kh);
    }
    // NativeScript views measure through core (JS); plain GTK widgets through GTK.
    if let Some(cb) = FOREIGN_MEASURE.with(|c| c.get()) {
        let px = core_px();
        // Negative ones stand for min and max content.
        let known = |v: f32| if v < 0.0 { v } else { v * px };
        if cb(widget.as_ptr(), known(kw), known(kh), known(aw), known(ah)) {
            let (w, h) = SCRATCH.with(|s| {
                let s = s.borrow();
                (s[0] / px, s[1] / px)
            });
            return engine::pack(
                if kw.is_nan() { w } else { kw },
                if kh.is_nan() { h } else { kh },
            );
        }
    }
    let (_, nat_w, ..) = widget.measure(gtk::Orientation::Horizontal, -1);
    let mut w = nat_w as f32;
    if !kw.is_nan() {
        w = kw;
    } else if aw >= 0.0 {
        w = w.min(aw);
    } else if aw == -1.0 {
        let (min_w, ..) = widget.measure(gtk::Orientation::Horizontal, -1);
        w = min_w as f32;
    }
    let h = if kh.is_nan() {
        let (_, nat_h, ..) = widget.measure(gtk::Orientation::Vertical, w.ceil() as i32);
        nat_h as f32
    } else {
        kh
    };
    engine::pack(w, h)
}

/// The leaf node standing for a non-Mason child; lives as long as the widget.
pub fn foreign_leaf(widget: &gtk::Widget) -> NodeRef {
    unsafe {
        if let Some(leaf) = widget.data::<NodeRef>(LEAF_KEY) {
            return leaf.as_ref().clone();
        }
    }
    let engine = mason();
    let leaf = engine.create_node();
    // The widget outlives its leaf: the qdata (and the measure with it) goes when it's finalized.
    engine.set_measure(leaf.id(), Some(foreign_measure), widget.as_ptr() as *mut _);
    unsafe { widget.set_data(LEAF_KEY, leaf.clone()) };
    leaf
}
