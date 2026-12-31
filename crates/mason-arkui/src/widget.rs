//! The widget tree. Every widget has an ArkUI node, and elements paint on a custom one.

use crate::events::EventController;
use crate::gdk::FrameClock;
use crate::glib::{
    self, translate::FromAddress, Cast, ControlFlow, Instance, IsA, Object, ObjectExt, ObjectImpl,
    ObjectType, Private, Subclass, WeakRef,
};
use crate::graphene::{Matrix, Point, Rect};
use crate::gsk::Transform;
use crate::ops::{self, Canvas, Op};
use crate::picture::{self, Picture};
use crate::platform::{self, density, wake, Node, Wake};
use crate::snapshot::Snapshot;
use crate::sys::*;
use crate::window::Window;
use std::any::Any;
use std::cell::{Cell, RefCell};

crate::class!(pub struct Widget: crate::ffi::GtkWidget);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeRequestMode {
    HeightForWidth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    Visible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectionType {
    TabForward,
    TabBackward,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextDirection {
    None,
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, Debug)]
pub struct PickFlags;

impl PickFlags {
    pub const DEFAULT: PickFlags = PickFlags;
}

pub trait Virtual {
    fn map(&self);
    fn unmap(&self);
    fn root(&self);
    fn unroot(&self);
    fn focus(&self, direction: DirectionType) -> bool;
    fn measure(&self, orientation: Orientation, for_size: i32) -> (i32, i32, i32, i32);
    fn size_allocate(&self, width: i32, height: i32);
    fn contains(&self, x: f64, y: f64) -> bool;
    fn snapshot(&self, snapshot: &Snapshot);
}

pub trait WidgetImpl: ObjectImpl {
    fn map(&self) {}
    fn unmap(&self) {}
    fn root(&self) {}
    fn unroot(&self) {}
    fn focus(&self, _direction: DirectionType) -> bool {
        false
    }
    fn request_mode(&self) -> SizeRequestMode {
        SizeRequestMode::HeightForWidth
    }
    fn measure(&self, _orientation: Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
        (0, 0, -1, -1)
    }
    fn size_allocate(&self, _width: i32, _height: i32, _baseline: i32) {}
    fn contains(&self, x: f64, y: f64) -> bool {
        self.parent_contains(x, y)
    }
    fn snapshot(&self, _snapshot: &Snapshot) {}
}

pub trait WidgetImplExt: ObjectImpl {
    fn parent_map(&self) {}
    fn parent_root(&self) {}
    fn parent_unroot(&self) {}
    fn parent_contains(&self, x: f64, y: f64) -> bool {
        in_box(&state(&glib::ObjectSubclassExt::obj(self)), x, y)
    }
}

impl<T: ObjectImpl> WidgetImplExt for T {}

fn in_box(s: &WidgetState, x: f64, y: f64) -> bool {
    let (w, h) = s.size.get();
    x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64
}

impl<T: WidgetImpl> Virtual for T {
    fn map(&self) {
        WidgetImpl::map(self);
    }
    fn unmap(&self) {
        WidgetImpl::unmap(self);
    }
    fn root(&self) {
        WidgetImpl::root(self);
    }
    fn unroot(&self) {
        WidgetImpl::unroot(self);
    }
    fn focus(&self, direction: DirectionType) -> bool {
        WidgetImpl::focus(self, direction)
    }
    fn measure(&self, orientation: Orientation, for_size: i32) -> (i32, i32, i32, i32) {
        WidgetImpl::measure(self, orientation, for_size)
    }
    fn size_allocate(&self, width: i32, height: i32) {
        WidgetImpl::size_allocate(self, width, height, -1);
    }
    fn contains(&self, x: f64, y: f64) -> bool {
        WidgetImpl::contains(self, x, y)
    }
    fn snapshot(&self, snapshot: &Snapshot) {
        WidgetImpl::snapshot(self, snapshot);
    }
}

struct WidgetSubclass<T>(Subclass<T>);

impl<T: WidgetImpl> Private for WidgetSubclass<T> {
    fn any(&self) -> &dyn Any {
        &self.0
    }
    fn widget(&self) -> Option<&dyn Virtual> {
        Some(self.0.imp())
    }
    fn dispose(&self) {
        self.0.imp().dispose();
    }
    fn attach(&self, owner: *const Instance) {
        self.0.set_owner(owner);
    }
}

#[doc(hidden)]
pub fn construct_widget<T: WidgetImpl>() -> T::Type {
    let state = WidgetState::new(platform::create(ARKUI_NODE_CUSTOM), true);
    state.paints.set(true);
    let widget = Instance::create(
        T::Type::static_class(),
        Box::new(WidgetSubclass(Subclass::new(T::default()))),
        Some(state),
    );
    widget.private::<Subclass<T>>().imp().constructed();
    T::Type::from_object(widget)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodePlace {
    /// Where its transform puts it.
    Transform,
    /// In the corner of its parent's.
    Origin,
    /// Not decided by its allocation.
    Elsewhere,
}

type Handler = std::rc::Rc<dyn Fn(&Widget)>;

pub struct WidgetState {
    node: Cell<Node>,
    is_owner: bool,
    /// Whether it draws with a snapshot, not with a node of ArkUI's or of the app.
    pub(crate) paints: Cell<bool>,
    parent: RefCell<Option<WeakRef<Widget>>>,
    pub(crate) children: RefCell<Vec<Widget>>,
    index: Cell<usize>,
    is_visible: Cell<bool>,
    is_child_visible: Cell<bool>,
    can_target: Cell<bool>,
    is_focusable: Cell<bool>,
    is_rooted: Cell<bool>,
    pub(crate) is_mapped: Cell<bool>,
    pub(crate) size: Cell<(f32, f32)>,
    /// From its coordinates to its parent's.
    pub(crate) transform: Cell<Matrix>,
    is_allocated: Cell<bool>,
    needs_allocation: Cell<bool>,
    /// The app holds it and lays it out.
    pub(crate) is_top: Cell<bool>,
    pub(crate) place: Cell<NodePlace>,
    resize_asked: Cell<bool>,
    is_turned: Cell<bool>,
    needs_draw: Cell<bool>,
    draws_when_placed: Cell<bool>,
    /// Drawn by a widget around it, as part of that one's picture.
    pub(crate) is_flattened: Cell<bool>,
    pub(crate) flat: RefCell<Option<std::rc::Rc<Vec<Op>>>>,
    /// Its picture depends on where widgets inside it are.
    follows_inside: Cell<bool>,
    pub(crate) picture: RefCell<Picture>,
    controllers: RefCell<Vec<EventController>>,
    on_map: RefCell<Vec<Handler>>,
    on_unmap: RefCell<Vec<Handler>>,
    cursor: RefCell<Option<String>>,
    /// A control that the widgets around it handle input for.
    pub(crate) is_passive: Cell<bool>,
    pub(crate) key_node: Cell<Node>,
    pub(crate) listeners: RefCell<Vec<crate::controls::Listener>>,
    is_sensitive: Cell<bool>,
    on_sensitive: RefCell<Vec<Handler>>,
}

thread_local! {
    static TO_ALLOCATE: RefCell<Vec<WeakRef<Widget>>> = const { RefCell::new(Vec::new()) };
    static TO_DRAW: RefCell<Vec<WeakRef<Widget>>> = const { RefCell::new(Vec::new()) };
    static FOLLOWERS: RefCell<Vec<WeakRef<Widget>>> = const { RefCell::new(Vec::new()) };
    static LAYOUT_WATCHERS: RefCell<Vec<(u32, std::rc::Rc<dyn Fn()>)>> = const { RefCell::new(Vec::new()) };
    static TICKS: RefCell<Vec<Tick>> = const { RefCell::new(Vec::new()) };
    static NEXT_WATCHER: Cell<u32> = const { Cell::new(0) };
    static SNAPSHOTTING: RefCell<Option<Widget>> = const { RefCell::new(None) };
    static IS_FLUSHING: Cell<bool> = const { Cell::new(false) };
    static LAID_OUT: Cell<bool> = const { Cell::new(false) };
    static HAS_MOVED: Cell<bool> = const { Cell::new(false) };
    static RESIZED: Cell<Option<extern "C" fn(*mut crate::ffi::GtkWidget)>> = const { Cell::new(None) };
}

type Tick = (
    WeakRef<Widget>,
    Box<dyn FnMut(&Widget, &FrameClock) -> ControlFlow>,
);

impl WidgetState {
    pub(crate) fn new(node: Node, is_owner: bool) -> Box<WidgetState> {
        Box::new(WidgetState {
            node: Cell::new(node),
            is_owner,
            paints: Cell::new(false),
            parent: RefCell::new(None),
            children: RefCell::default(),
            index: Cell::new(0),
            is_visible: Cell::new(true),
            is_child_visible: Cell::new(true),
            can_target: Cell::new(true),
            is_focusable: Cell::new(false),
            is_rooted: Cell::new(false),
            is_mapped: Cell::new(false),
            size: Cell::new((0.0, 0.0)),
            transform: Cell::new(Matrix::IDENTITY),
            is_allocated: Cell::new(false),
            needs_allocation: Cell::new(false),
            is_top: Cell::new(false),
            place: Cell::new(NodePlace::Transform),
            resize_asked: Cell::new(false),
            is_turned: Cell::new(false),
            needs_draw: Cell::new(false),
            draws_when_placed: Cell::new(false),
            is_flattened: Cell::new(false),
            flat: RefCell::new(None),
            follows_inside: Cell::new(false),
            picture: RefCell::default(),
            controllers: RefCell::default(),
            on_map: RefCell::default(),
            on_unmap: RefCell::default(),
            cursor: RefCell::new(None),
            is_passive: Cell::new(false),
            key_node: Cell::new(std::ptr::null_mut()),
            listeners: RefCell::default(),
            is_sensitive: Cell::new(true),
            on_sensitive: RefCell::default(),
        })
    }

    pub(crate) fn node(&self) -> Node {
        self.node.get()
    }
}

impl Drop for WidgetState {
    fn drop(&mut self) {
        let node = self.node.get();
        if self.is_owner && !node.is_null() {
            self.picture.borrow_mut().dispose();
            unsafe {
                if !self.key_node.get().is_null() {
                    node!(disposeNode(self.key_node.get()));
                }
                node!(disposeNode(node));
            }
        }
    }
}

pub(crate) fn state<T: ObjectType>(widget: &T) -> &WidgetState {
    widget.as_object().0.widget.as_deref().expect("a widget")
}

fn virtual_of(widget: &Widget) -> Option<&dyn Virtual> {
    widget.as_object().0.virtual_widget()
}

/// The widget for a node this crate didn't make.
pub(crate) fn foreign(node: Node) -> Widget {
    let widget = Widget::from_object(Object::plain(
        Widget::static_class(),
        Some(WidgetState::new(node, false)),
    ));
    widget.as_ptr();
    widget
}

/// A new view of the app has this node, or its view is gone.
pub fn set_view(address: usize, exists: bool) {
    if Object::from_address(address).is_some_and(|o| state(&o).is_owner) {
        return;
    }
    Object::unlist(address);
    if exists {
        foreign(address as Node);
        glib::hold(address);
    }
}

impl Widget {
    pub(crate) fn owning(node: Node) -> Widget {
        let widget = Widget::from_object(Object::plain(
            Widget::static_class(),
            Some(WidgetState::new(node, true)),
        ));
        widget.as_ptr();
        widget
    }

    pub fn node(&self) -> Node {
        state(self).node()
    }

    /// Whether a snapshot can draw it and all that is in it.
    pub(crate) fn is_paintable(&self) -> bool {
        state(self).paints.get()
            && state(self)
                .children
                .borrow()
                .iter()
                .all(Widget::is_paintable)
    }

    fn position(&self) -> Option<(Widget, usize)> {
        let parent = self.inner_parent()?;
        let at = state(self).index.get();
        let children = state(&parent).children.borrow();
        if children.get(at) != Some(self) {
            children
                .iter()
                .enumerate()
                .for_each(|(i, c)| state(c).index.set(i));
        }
        drop(children);
        let at = state(self).index.get();
        Some((parent, at))
    }

    pub(crate) fn inner_parent(&self) -> Option<Widget> {
        state(self)
            .parent
            .borrow()
            .as_ref()
            .and_then(WeakRef::even_disposed)
    }

    fn sibling(&self, by: isize) -> Option<Widget> {
        let (parent, at) = self.position()?;
        let children = state(&parent).children.borrow();
        children.get(at.checked_add_signed(by)?).cloned()
    }

    fn put_at(&self, parent: &Widget, at: usize) {
        if self.inner_parent().as_ref() == Some(parent) {
            let from = self.position().map_or(0, |p| p.1);
            let mut children = state(parent).children.borrow_mut();
            let child = children.remove(from);
            let at = if from < at { at - 1 } else { at };
            children.insert(at, child);
        } else {
            self.unparent();
            state(parent).children.borrow_mut().insert(at, self.clone());
            state(self).parent.replace(Some(parent.downgrade()));
            if state(self).is_top.replace(false) {
                state(self).place.set(NodePlace::Transform);
            }
            state(self).needs_allocation.set(true);
            self.set_rooted(state(parent).is_rooted.get());
            self.queue_draw();
        }
        parent.queue_draw();
    }

    fn set_rooted(&self, on: bool) {
        if state(self).is_rooted.get() == on {
            return self.sync_mapped();
        }
        if !on {
            state(self).is_rooted.set(false);
            self.sync_mapped();
            state(self).is_rooted.set(true);
        }
        let children = state(self).children.borrow().clone();
        if on {
            state(self).is_rooted.set(true);
            if let Some(v) = virtual_of(self) {
                v.root();
            }
            children.iter().for_each(|c| c.set_rooted(true));
        } else {
            children.iter().for_each(|c| c.set_rooted(false));
            if let Some(v) = virtual_of(self) {
                v.unroot();
            }
            Window::main().widget_left(self);
            state(self).is_rooted.set(false);
        }
        self.sync_mapped();
    }

    fn sync_mapped(&self) {
        let s = state(self);
        let above = self
            .inner_parent()
            .is_none_or(|p| state(&p).is_mapped.get());
        let on = above && s.is_rooted.get() && s.is_visible.get() && s.is_child_visible.get();
        if s.is_mapped.replace(on) == on {
            return;
        }
        let handlers = if on { &s.on_map } else { &s.on_unmap }.borrow().clone();
        if on {
            if let Some(v) = virtual_of(self) {
                v.map();
            }
        }
        handlers.iter().for_each(|h| h(self));
        s.children
            .borrow()
            .clone()
            .iter()
            .for_each(Widget::sync_mapped);
        if !on {
            if let Some(v) = virtual_of(self) {
                v.unmap();
            }
        }
    }

    pub(crate) fn place(&self, width: f32, height: f32, transform: Matrix) {
        let s = state(self);
        let before = s.size.replace((width, height));
        let is_resized = !s.is_allocated.replace(true) || before != (width, height);
        let is_moved = s.transform.replace(transform) != transform;
        if is_moved || is_resized || s.needs_allocation.get() {
            LAID_OUT.with(|l| l.set(true));
        }
        if s.needs_allocation.replace(false) || is_resized {
            s.resize_asked.set(false);
            if let Some(v) = virtual_of(self) {
                v.size_allocate(width.round() as i32, height.round() as i32);
            }
        }
        if is_moved || is_resized {
            HAS_MOVED.with(|m| m.set(true));
        }
        if s.draws_when_placed.replace(false) || is_resized {
            self.queue_draw();
        }
        if (is_resized || is_moved) && s.place.get() != NodePlace::Elsewhere {
            self.move_node();
            if let Some(parent) = self.inner_parent().filter(|p| {
                state(p).follows_inside.get() || s.is_flattened.get() || state(p).is_flattened.get()
            }) {
                parent.queue_draw();
            }
        }
    }

    fn move_node(&self) {
        let s = state(self);
        let (node, d) = (s.node(), density());
        let at_origin = s.place.get() == NodePlace::Origin;
        let m = if at_origin {
            Matrix::IDENTITY
        } else {
            s.transform.get()
        };
        let (w, h) = s.size.get();
        let origin = m.map(0.0, 0.0);
        let (x, y) = ((origin.x() * d).round(), (origin.y() * d).round());
        let end = |from: f32, length: f32, at: f32| ((from + length) * d).round() - at;
        let (width, height) = (end(origin.x(), w, x), end(origin.y(), h, y));
        platform::set_i32(
            node,
            NODE_LAYOUT_RECT,
            &[x as i32, y as i32, width as i32, height as i32],
        );
        let is_turned = !m.is_translation();
        if is_turned {
            let scaled = Matrix::affine(1.0 / d, 0.0, 0.0, 1.0 / d, 0.0, 0.0);
            let back = Matrix::affine(d, 0.0, 0.0, d, -x, -y);
            platform::set_f32(node, NODE_TRANSFORM_CENTER, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            platform::set_f32(node, NODE_TRANSFORM, &scaled.then(&m).then(&back).0);
        } else if s.is_turned.get() {
            platform::reset(node, NODE_TRANSFORM);
        }
        s.is_turned.set(is_turned);
    }

    /// Records what it draws, children included as [`Op::Child`].
    pub(crate) fn record(&self) -> Vec<Op> {
        let before = SNAPSHOTTING.with(|s| s.replace(Some(self.clone())));
        let snapshot = Snapshot::new();
        if let Some(v) = virtual_of(self) {
            v.snapshot(&snapshot);
        }
        SNAPSHOTTING.with(|s| s.replace(before));
        snapshot.into_ops()
    }

    /// The matrix to the window's coordinates.
    fn to_window(&self) -> Matrix {
        let mut m = Matrix::IDENTITY;
        let mut at = self.clone();
        while let Some(parent) = at.inner_parent() {
            m = m.then(&state(&at).transform.get());
            at = parent;
        }
        if at.is::<Window>() {
            return m;
        }
        let (x, y) = platform::position_in_window(at.node());
        m.then(&Matrix::translate(x, y))
    }

    fn matrix_to(&self, to: &Widget) -> Option<Matrix> {
        let mut m = Matrix::IDENTITY;
        let mut at = self.clone();
        loop {
            if at == *to {
                return Some(m);
            }
            let Some(parent) = at.inner_parent() else {
                break;
            };
            m = m.then(&state(&at).transform.get());
            at = parent;
        }
        if to.is::<Window>() {
            return Some(self.to_window());
        }
        Some(self.to_window().then(&to.to_window().inverse()?))
    }

    pub(crate) fn picks(&self, x: f64, y: f64) -> Option<Widget> {
        let s = state(self);
        if !s.is_visible.get()
            || !s.is_child_visible.get()
            || !s.can_target.get()
            || !s.is_sensitive.get()
        {
            return None;
        }
        let children = s.children.borrow().clone();
        for child in children.iter().rev() {
            let Some(inverse) = state(child).transform.get().inverse() else {
                continue;
            };
            let p = inverse.map(x as f32, y as f32);
            if let Some(found) = child.picks(p.x() as f64, p.y() as f64) {
                return Some(found);
            }
        }
        let is_inside = virtual_of(self).map_or_else(|| in_box(s, x, y), |v| v.contains(x, y));
        is_inside.then(|| self.clone())
    }

    pub(crate) fn controllers(&self) -> Vec<EventController> {
        state(self).controllers.borrow().clone()
    }

    pub(crate) fn cursor(&self) -> Option<String> {
        state(self).cursor.borrow().clone()
    }
}

/// Called with the topmost widget when it wants to be laid out again.
pub fn set_resize_handler(handler: Option<extern "C" fn(*mut crate::ffi::GtkWidget)>) {
    RESIZED.with(|r| r.set(handler));
}

/// Lays out a widget the app holds, whose size is in px.
pub fn layout_top(widget: &Widget, width: f32, height: f32) {
    let s = state(widget);
    if widget.inner_parent().is_some() {
        return;
    }
    if !s.is_top.replace(true) {
        s.place.set(NodePlace::Elsewhere);
        crate::window::watch_top(widget);
    }
    widget.set_rooted(true);
    let d = density();
    widget.place(width / d, height / d, Matrix::IDENTITY);
    flush();
}

/// A widget the app took out of its window, or put back.
pub(crate) fn top_attached(widget: &Widget, on: bool) {
    if state(widget).is_top.get() {
        widget.set_rooted(on);
    }
}

pub(crate) fn watch_layout(run: impl Fn() + 'static) -> u32 {
    let id = NEXT_WATCHER.with(|n| n.replace(n.get() + 1));
    LAYOUT_WATCHERS.with(|w| w.borrow_mut().push((id, std::rc::Rc::new(run))));
    id
}

pub(crate) fn unwatch_layout(id: u32) {
    LAYOUT_WATCHERS.with(|w| w.borrow_mut().retain(|w| w.0 != id));
}

const PASSES: usize = 4;

/// Applies what was queued: sizes first, then pictures.
pub fn flush() {
    if IS_FLUSHING.with(|f| f.replace(true)) {
        return;
    }
    for _ in 0..PASSES {
        let mut queued = take(&TO_ALLOCATE);
        queued.sort_by_cached_key(|w| {
            std::iter::successors(w.inner_parent(), Widget::inner_parent).count()
        });
        for widget in queued {
            let s = state(&widget);
            if s.needs_allocation.get() && s.is_allocated.get() {
                let (w, h) = s.size.get();
                widget.place(w, h, s.transform.get());
            }
        }
        if LAID_OUT.with(|l| l.replace(false)) {
            let watchers: Vec<_> =
                LAYOUT_WATCHERS.with(|w| w.borrow().iter().map(|w| w.1.clone()).collect());
            watchers.iter().for_each(|w| w());
        }
        if TO_ALLOCATE.with(|q| q.borrow().is_empty()) {
            break;
        }
    }
    if HAS_MOVED.with(|m| m.replace(false)) {
        queue_followers();
    }
    let mut drawn = false;
    loop {
        let queued = take(&TO_DRAW);
        if queued.is_empty() {
            break;
        }
        if !std::mem::replace(&mut drawn, true) {
            queue_followers();
        }
        for widget in queued {
            draw(&widget);
        }
    }
    IS_FLUSHING.with(|f| f.set(false));
    if TO_ALLOCATE.with(|q| !q.borrow().is_empty()) {
        wake(Wake::Draw, 0.0);
    }
}

fn take(queue: &'static std::thread::LocalKey<RefCell<Vec<WeakRef<Widget>>>>) -> Vec<Widget> {
    queue
        .with(|q| std::mem::take(&mut *q.borrow_mut()))
        .iter()
        .filter_map(WeakRef::upgrade)
        .collect()
}

/// Widgets that show others, and those they are in, whose pictures they are made from.
fn queue_followers() {
    let followers: Vec<Widget> =
        FOLLOWERS.with(|f| f.borrow().iter().filter_map(WeakRef::upgrade).collect());
    for follower in followers {
        let top = std::iter::successors(Some(follower.clone()), Widget::inner_parent).last();
        top.iter().for_each(|t| t.queue_draw());
        follower.queue_draw();
    }
}

fn draw(widget: &Widget) {
    let s = state(widget);
    if !s.needs_draw.replace(false)
        || s.is_flattened.get()
        || !s.paints.get()
        || !s.is_allocated.get()
    {
        return;
    }
    let ops = widget.record();
    let next = picture::split(widget, ops);
    for child in &next.children {
        if state(child).is_flattened.replace(false) {
            child.queue_draw();
        }
    }
    picture::apply(widget, next);
}

/// Runs what was asked for: `kind` is a [`Wake`].
pub fn run(kind: i32) {
    match kind {
        0 => platform::woken(Wake::Draw),
        1 => {
            platform::woken(Wake::Frame);
            FrameClock::next();
            let ticks = TICKS.with(|t| std::mem::take(&mut *t.borrow_mut()));
            for (weak, mut run) in ticks {
                let Some(widget) = weak.upgrade() else {
                    continue;
                };
                if run(&widget, &FrameClock) == ControlFlow::Continue {
                    TICKS.with(|t| t.borrow_mut().push((weak, run)));
                    wake(Wake::Frame, 0.0);
                }
            }
        }
        _ => glib::run_sources(),
    }
    flush();
}

pub(crate) extern "C" fn on_draw(event: *mut ArkUI_NodeCustomEvent) {
    unsafe {
        let node = OH_ArkUI_NodeCustomEvent_GetUserData(event);
        let Some(object) = Object::from_address(node as usize) else {
            return;
        };
        let ops = {
            let picture = state(&object).picture.borrow();
            match OH_ArkUI_NodeCustomEvent_GetEventType(event) {
                ARKUI_NODE_CUSTOM_EVENT_ON_DRAW => picture.back.clone(),
                ARKUI_NODE_CUSTOM_EVENT_ON_FOREGROUND_DRAW => picture.front.clone(),
                _ => return,
            }
        };
        let context = OH_ArkUI_NodeCustomEvent_GetDrawContextInDraw(event);
        let raw = OH_ArkUI_DrawContext_GetCanvas(context) as *mut OH_Drawing_Canvas;
        if raw.is_null() || ops.is_empty() {
            return;
        }
        let canvas = Canvas::borrowed(raw);
        canvas.save();
        canvas.scale(density(), density());
        ops::draw(&ops, &canvas);
        canvas.restore();
    }
}

pub trait WidgetExt: IsA<Widget> {
    fn parent(&self) -> Option<Widget> {
        let me: &Widget = self.upcast_ref();
        if let Some(parent) = me.inner_parent() {
            return Some(parent);
        }
        if !state(me).is_rooted.get() || me.is::<Window>() {
            return None;
        }
        let around = unsafe { node!(getParent(me.node())) };
        if around.is_null() {
            return Some(Window::main().upcast());
        }
        let around = Widget::from_address(around as usize);
        state(&around).is_rooted.set(true);
        Some(around)
    }
    fn first_child(&self) -> Option<Widget> {
        state(self).children.borrow().first().cloned()
    }
    fn last_child(&self) -> Option<Widget> {
        state(self).children.borrow().last().cloned()
    }
    fn next_sibling(&self) -> Option<Widget> {
        self.upcast_ref::<Widget>().sibling(1)
    }
    fn prev_sibling(&self) -> Option<Widget> {
        self.upcast_ref::<Widget>().sibling(-1)
    }
    fn set_parent(&self, parent: &impl IsA<Widget>) {
        let end = state(parent).children.borrow().len();
        self.upcast_ref::<Widget>().put_at(parent.upcast_ref(), end);
    }
    fn unparent(&self) {
        let me: &Widget = self.upcast_ref();
        let Some((parent, at)) = me.position() else {
            return;
        };
        me.set_rooted(false);
        state(&parent).picture.borrow_mut().remove(me);
        let taken = state(&parent).children.borrow_mut().remove(at);
        state(me).parent.replace(None);
        parent.queue_draw();
        drop(taken);
    }
    fn insert_before(&self, parent: &impl IsA<Widget>, sibling: Option<&Widget>) {
        let at = sibling
            .and_then(Widget::position)
            .map_or_else(|| state(parent).children.borrow().len(), |p| p.1);
        self.upcast_ref::<Widget>().put_at(parent.upcast_ref(), at);
    }
    fn insert_after(&self, parent: &impl IsA<Widget>, sibling: Option<&Widget>) {
        let at = sibling.and_then(Widget::position).map_or(0, |p| p.1 + 1);
        self.upcast_ref::<Widget>().put_at(parent.upcast_ref(), at);
    }
    fn is_ancestor(&self, ancestor: &impl IsA<Widget>) -> bool {
        std::iter::successors(
            self.upcast_ref::<Widget>().inner_parent(),
            Widget::inner_parent,
        )
        .any(|w| w == *ancestor)
    }

    fn root(&self) -> Option<Window> {
        (self.is::<Window>() || state(self).is_rooted.get()).then(Window::main)
    }
    fn native(&self) -> Option<Window> {
        self.root()
    }
    fn is_mapped(&self) -> bool {
        state(self).is_mapped.get()
    }
    fn is_visible(&self) -> bool {
        state(self).is_visible.get()
    }
    fn set_visible(&self, on: bool) {
        if state(self).is_visible.replace(on) != on {
            let me: &Widget = self.upcast_ref();
            me.sync_mapped();
            me.queue_resize();
            if let Some(parent) = me.inner_parent() {
                parent.queue_draw();
            }
        }
    }
    fn is_child_visible(&self) -> bool {
        state(self).is_child_visible.get()
    }
    fn set_child_visible(&self, on: bool) {
        if state(self).is_child_visible.replace(on) != on {
            let me: &Widget = self.upcast_ref();
            me.sync_mapped();
            if let Some(parent) = me.inner_parent() {
                parent.queue_draw();
            }
        }
    }
    fn can_target(&self) -> bool {
        state(self).can_target.get()
    }
    fn set_can_target(&self, on: bool) {
        state(self).can_target.set(on);
    }
    fn set_overflow(&self, _overflow: Overflow) {}
    fn opacity(&self) -> f64 {
        platform::get_f32(state(self).node(), NODE_OPACITY, 0).unwrap_or(1.0) as f64
    }
    /// Whether it and those it is in take input.
    fn is_sensitive(&self) -> bool {
        std::iter::successors(
            Some(self.upcast_ref::<Widget>().clone()),
            Widget::inner_parent,
        )
        .all(|w| state(&w).is_sensitive.get())
    }
    fn set_sensitive(&self, on: bool) {
        let s = state(self);
        if s.is_sensitive.replace(on) == on {
            return;
        }
        platform::set_i32(s.node(), NODE_ENABLED, &[on as i32]);
        let handlers = s.on_sensitive.borrow().clone();
        handlers.iter().for_each(|h| h(self.upcast_ref()));
    }
    fn connect_sensitive_notify(&self, run: impl Fn(&Self) + 'static) {
        state(self).on_sensitive.borrow_mut().push(handler(run));
    }

    fn width(&self) -> i32 {
        state(self).size.get().0.round() as i32
    }
    fn height(&self) -> i32 {
        state(self).size.get().1.round() as i32
    }
    /// The size it was allocated, which may have fractions.
    fn exact_size(&self) -> (f32, f32) {
        state(self).size.get()
    }
    /// Minimum, natural and baselines.
    fn measure(&self, orientation: Orientation, for_size: i32) -> (i32, i32, i32, i32) {
        let me: &Widget = self.upcast_ref();
        if let Some(v) = virtual_of(me) {
            return v.measure(orientation, for_size);
        }
        let (w, h) = match orientation {
            Orientation::Horizontal => platform::natural_size(me.node(), -1.0, for_size as f32),
            Orientation::Vertical => platform::natural_size(me.node(), for_size as f32, -1.0),
        };
        let size = if orientation == Orientation::Horizontal {
            w
        } else {
            h
        };
        (0, size.ceil() as i32, -1, -1)
    }
    fn allocate(&self, width: i32, height: i32, _baseline: i32, transform: Option<Transform>) {
        self.allocate_exact(width as f32, height as f32, transform.unwrap_or_default());
    }
    fn allocate_exact(&self, width: f32, height: f32, transform: Transform) {
        self.upcast_ref::<Widget>()
            .place(width, height, transform.to_matrix());
    }
    fn queue_allocate(&self) {
        let me: &Widget = self.upcast_ref();
        if !state(me).needs_allocation.replace(true) {
            TO_ALLOCATE.with(|q| q.borrow_mut().push(me.downgrade()));
            wake(Wake::Draw, 0.0);
        }
    }
    fn queue_resize(&self) {
        let mut at: Widget = self.upcast_ref::<Widget>().clone();
        state(&at).needs_allocation.set(true);
        while let Some(parent) = at.inner_parent() {
            at = parent;
            state(&at).needs_allocation.set(true);
        }
        if state(&at).is_top.get() && !state(&at).resize_asked.replace(true) {
            if let Some(handler) = RESIZED.with(Cell::get) {
                handler(at.as_ptr());
            }
        }
    }
    fn queue_draw_when_placed(&self) {
        state(self).draws_when_placed.set(true);
    }
    fn queue_draw(&self) {
        let mut at: Widget = self.upcast_ref::<Widget>().clone();
        let mut is_drawn = false;
        loop {
            let s = state(&at);
            s.flat.replace(None);
            if !is_drawn || s.follows_inside.get() {
                if !s.needs_draw.replace(true) {
                    TO_DRAW.with(|q| q.borrow_mut().push(at.downgrade()));
                }
                is_drawn = !s.is_flattened.get();
            }
            match at.inner_parent() {
                Some(parent) => at = parent,
                None => break,
            }
        }
        wake(Wake::Draw, 0.0);
    }
    fn is_flattened(&self) -> bool {
        state(self).is_flattened.get()
    }
    fn set_follows_draws(&self, on: bool) {
        let me: &Widget = self.upcast_ref();
        FOLLOWERS.with(|f| {
            let mut followers = f.borrow_mut();
            followers.retain(|w| w.upgrade().is_some_and(|w| w != *me));
            if on {
                followers.push(me.downgrade());
            }
        });
    }
    fn snapshot_child(&self, child: &impl IsA<Widget>, snapshot: &Snapshot) {
        snapshot.add(Op::Child(child.upcast_ref::<Widget>().clone()));
    }

    fn compute_transform(&self, to: &impl IsA<Widget>) -> Option<Matrix> {
        let to: &Widget = to.upcast_ref();
        SNAPSHOTTING.with(|s| {
            if s.borrow().as_ref() == Some(to) {
                state(to).follows_inside.set(true);
            }
        });
        self.upcast_ref::<Widget>().matrix_to(to)
    }
    fn compute_point(&self, to: &impl IsA<Widget>, point: &Point) -> Option<Point> {
        self.compute_transform(to).map(|m| m.transform_point(point))
    }
    fn compute_bounds(&self, to: &impl IsA<Widget>) -> Option<Rect> {
        let (w, h) = self.exact_size();
        self.compute_transform(to)
            .map(|m| m.transform_bounds(&Rect::new(0.0, 0.0, w, h)))
    }
    fn pick(&self, x: f64, y: f64, _flags: PickFlags) -> Option<Widget> {
        let me: &Widget = self.upcast_ref();
        match me.downcast_ref::<Window>() {
            Some(window) => window.pick_at(x, y),
            None => me.picks(x, y),
        }
    }
    fn contains(&self, x: f64, y: f64) -> bool {
        let me: &Widget = self.upcast_ref();
        virtual_of(me).map_or_else(|| in_box(state(me), x, y), |v| v.contains(x, y))
    }

    fn add_controller(&self, controller: impl IsA<EventController>) {
        let controller: EventController = controller.upcast();
        controller.set_widget(Some(self.upcast_ref()));
        state(self).controllers.borrow_mut().insert(0, controller);
    }
    fn remove_controller(&self, controller: &impl IsA<EventController>) {
        let controller: &EventController = controller.upcast_ref();
        controller.set_widget(None);
        state(self)
            .controllers
            .borrow_mut()
            .retain(|c| c != controller);
    }

    fn is_focusable(&self) -> bool {
        state(self).is_focusable.get()
    }
    fn set_focusable(&self, on: bool) {
        state(self).is_focusable.set(on);
    }
    fn is_focus(&self) -> bool {
        Window::main().focus_widget().is_some_and(|w| w == *self)
    }
    fn grab_focus(&self) -> bool {
        let me: &Widget = self.upcast_ref();
        if !me.is_mapped() || !(me.is_focusable() || !state(me).paints.get()) {
            return false;
        }
        Window::main().move_focus_to(Some(me));
        true
    }
    fn focus_child(&self) -> Option<Widget> {
        let focused = Window::main().focus_widget()?;
        std::iter::successors(Some(focused), Widget::inner_parent)
            .find(|w| w.inner_parent().is_some_and(|p| p == *self))
    }
    fn child_focus(&self, direction: DirectionType) -> bool {
        let me: &Widget = self.upcast_ref();
        if !me.is_mapped() {
            return false;
        }
        match virtual_of(me) {
            Some(v) => v.focus(direction),
            None => state(me).is_focusable.get() && !me.is_focus() && me.grab_focus(),
        }
    }

    /// Pixels in a CSS pixel, rounded up.
    fn scale_factor(&self) -> i32 {
        density().ceil() as i32
    }
    fn create_pango_context(&self) -> crate::pango::Context {
        crate::pango::Context::default()
    }
    fn pango_context(&self) -> crate::pango::Context {
        self.create_pango_context()
    }
    fn create_pango_layout(&self, text: Option<&str>) -> crate::pango::Layout {
        let layout = crate::pango::Layout::new(&self.create_pango_context());
        layout.set_text(text.unwrap_or_default());
        layout
    }

    fn set_cursor_from_name(&self, name: Option<&str>) {
        state(self).cursor.replace(name.map(str::to_string));
        crate::window::cursor_changed();
    }

    fn add_tick_callback(&self, mut run: impl FnMut(&Self, &FrameClock) -> ControlFlow + 'static) {
        let run = move |w: &Widget, clock: &FrameClock| {
            run(w.downcast_ref::<Self>().expect("the same widget"), clock)
        };
        TICKS.with(|t| {
            t.borrow_mut()
                .push((self.upcast_ref::<Widget>().downgrade(), Box::new(run)))
        });
        wake(Wake::Frame, 0.0);
    }

    fn connect_map(&self, run: impl Fn(&Self) + 'static) {
        state(self).on_map.borrow_mut().push(handler(run));
    }
    fn connect_unmap(&self, run: impl Fn(&Self) + 'static) {
        state(self).on_unmap.borrow_mut().push(handler(run));
    }
    /// Runs after widgets were laid out, until [`Layouts`] is dropped.
    fn after_layout(&self, run: impl Fn(&Self) + 'static) -> Layouts {
        let weak = self.downgrade();
        Layouts(watch_layout(move || {
            if let Some(widget) = weak.upgrade() {
                run(&widget);
            }
        }))
    }
}

impl<T: IsA<Widget>> WidgetExt for T {}

fn handler<T: IsA<Widget>>(run: impl Fn(&T) + 'static) -> Handler {
    std::rc::Rc::new(move |w| run(w.downcast_ref::<T>().expect("the same widget")))
}

pub struct Layouts(u32);

impl Drop for Layouts {
    fn drop(&mut self) {
        unwatch_layout(self.0);
    }
}

pub(crate) fn register_draw(node: Node, kind: ArkUI_NodeCustomEventType) {
    unsafe {
        node!(addNodeCustomEventReceiver(node, Some(on_draw)));
        node!(registerNodeCustomEvent(
            node,
            kind,
            kind as i32,
            node as *mut _
        ));
    }
}

pub(crate) fn redraw(node: Node) {
    unsafe { node!(markDirty(node, NODE_NEED_RENDER)) };
}
