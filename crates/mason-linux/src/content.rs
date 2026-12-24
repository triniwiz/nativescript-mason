//! A container's children in author order, and the anonymous texts its inline ones are drawn in.

use crate::element::{element_of, is_internal, Element, Kind};
use crate::{engine, order, positioning, stacking};
use crate::text::{self, Entry};
use crate::textnode::TextNode;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use mason_core::runs::{self, Flow, Grouping};
use std::cell::{Cell, RefCell};

const CONTAINER_KEY: &str = "mason-container";

#[derive(Clone)]
pub enum Item {
    Run(TextNode),
    /// A `<br>`, and the run that stands for it inside a text.
    Break(Element, TextNode),
    Widget(gtk::Widget),
}

#[derive(Default)]
pub struct Content {
    items: Vec<Item>,
    anonymous: Vec<Element>,
    font_family: String,
    queued: bool,
    removed: bool,
    layout: (bool, Grouping),
}

thread_local! {
    static PENDING: RefCell<Vec<glib::WeakRef<Element>>> = const { RefCell::new(Vec::new()) };
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
}

impl Item {
    fn is(&self, object: &glib::Object) -> bool {
        match self {
            Item::Run(run) => run.upcast_ref::<glib::Object>() == object,
            Item::Break(br, _) => br.upcast_ref::<glib::Object>() == object,
            Item::Widget(widget) => widget.upcast_ref::<glib::Object>() == object,
        }
    }

    fn object(&self) -> &glib::Object {
        match self {
            Item::Run(run) => run.upcast_ref(),
            Item::Break(br, _) => br.upcast_ref(),
            Item::Widget(widget) => widget.upcast_ref(),
        }
    }

    fn widget(&self) -> Option<&gtk::Widget> {
        match self {
            Item::Run(_) => None,
            Item::Break(br, _) => Some(br.upcast_ref()),
            Item::Widget(widget) => Some(widget),
        }
    }

    /// What is among the container's GTK children for it.
    fn placed(&self) -> Option<gtk::Widget> {
        self.widget().map(positioning::placed)
    }

    fn element(&self) -> Option<Element> {
        match self {
            Item::Widget(widget) => element_of(widget),
            _ => None,
        }
    }
}

fn container_of(object: &glib::Object) -> Option<Element> {
    if let Some(run) = object.downcast_ref::<TextNode>() {
        return run.container();
    }
    let widget = object.downcast_ref::<gtk::Widget>()?;
    match element_of(widget) {
        Some(el) => el.imp().container.upgrade(),
        None => unsafe {
            widget
                .data::<glib::WeakRef<Element>>(CONTAINER_KEY)
                .and_then(|c| c.as_ref().upgrade())
        },
    }
}

fn set_container(object: &glib::Object, container: Option<&Element>) {
    if let Some(run) = object.downcast_ref::<TextNode>() {
        run.set_container(container);
        return;
    }
    let Some(widget) = object.downcast_ref::<gtk::Widget>() else {
        return;
    };
    if let Some(el) = element_of(widget) {
        el.imp().container.set(container);
        return;
    }
    let weak = glib::WeakRef::new();
    weak.set(container);
    unsafe { widget.set_data(CONTAINER_KEY, weak) };
}

fn is_plain_text(el: &Element) -> bool {
    el.kind() == Kind::Text
}

pub fn is_out_of_flow(widget: &gtk::Widget) -> bool {
    widget.is::<positioning::StandIn>()
        || Element::from_widget(widget).is_some_and(|el| runs::flow_of(el.style().0) == Flow::OutOfFlow)
}

/// An inline element its out-of-flow children are placed in is laid out as a box.
fn joins_text(el: &Element) -> bool {
    let style = el.style().0;
    is_plain_text(el)
        && runs::joins_text(style)
        && stacking::blend_mode(el) == 0
        && !(runs::is_positioned(style)
            && el
                .imp()
                .content
                .borrow()
                .items
                .iter()
                .any(|i| matches!(i, Item::Widget(w) if is_out_of_flow(w))))
}

fn signature(el: &Element) -> u8 {
    let fixed = positioning::is_fixed(el.upcast_ref());
    runs::flow_of(el.style().0) as u8 | (u8::from(joins_text(el)) << 4) | (u8::from(fixed) << 5)
}

fn layout_of(el: &Element) -> (bool, Grouping) {
    let style = el.style().0;
    (runs::lays_out_items(style), runs::grouping_of(style))
}

pub fn insert(el: &Element, object: &glib::Object, index: i32) {
    if el.upcast_ref::<glib::Object>() == object {
        return;
    }
    let item = if let Some(run) = object.downcast_ref::<TextNode>() {
        Item::Run(run.clone())
    } else if let Some(widget) = object.downcast_ref::<gtk::Widget>() {
        match Element::from_widget(widget) {
            Some(br) if br.kind() == Kind::Br => {
                let run = TextNode::new();
                run.set_break(true);
                Item::Break(br, run)
            }
            _ => Item::Widget(widget.clone()),
        }
    } else {
        return;
    };
    if let Some(old) = container_of(object) {
        remove(&old, object);
    }
    {
        let mut content = el.imp().content.borrow_mut();
        let at = usize::try_from(index).map_or(content.items.len(), |i| i.min(content.items.len()));
        content.items.insert(at, item);
    }
    set_container(object, Some(el));
    queue(el);
}

pub fn remove(el: &Element, object: &glib::Object) {
    let item = {
        let mut content = el.imp().content.borrow_mut();
        let Some(at) = content.items.iter().position(|i| i.is(object)) else {
            return;
        };
        content.removed = true;
        content.items.remove(at)
    };
    set_container(object, None);
    detach(el, &item);
    queue(el);
}

pub fn clear(el: &Element) {
    let (items, anonymous) = {
        let mut content = el.imp().content.borrow_mut();
        content.removed = true;
        (
            std::mem::take(&mut content.items),
            std::mem::take(&mut content.anonymous),
        )
    };
    for text in &anonymous {
        text::clear_runs(text);
        el.remove_child(text.upcast_ref());
    }
    if el.kind().is_text() {
        text::clear_runs(el);
    }
    for item in &items {
        set_container(item.object(), None);
        if let Some(widget) = item.placed() {
            el.remove_child(&widget);
        }
        if let Some(widget) = item.widget() {
            positioning::release(widget);
        }
    }
    queue(el);
}

fn detach(el: &Element, item: &Item) {
    if let Item::Run(run) | Item::Break(_, run) = item {
        if let Some(text) = run.owner() {
            text::remove_run(&text, run);
        }
    }
    let Some(widget) = item.placed() else { return };
    if let Some(child) = Element::from_widget(&widget) {
        let host = child.text_state().as_ref().and_then(|t| t.host.upgrade());
        if let Some(host) = host {
            text::remove_inline_text(&host, &child);
            return;
        }
    }
    let host = {
        let content = el.imp().content.borrow();
        std::iter::once(el)
            .chain(&content.anonymous)
            .find(|text| text::has_inline_box(text, &widget))
            .cloned()
    };
    match host {
        Some(host) => text::remove_inline_box(&host, &widget),
        None => el.remove_child(&widget),
    }
    if let Some(widget) = item.widget() {
        positioning::release(widget);
    }
}

pub fn set_font_family(el: &Element, family: &str) {
    let anonymous = {
        let mut content = el.imp().content.borrow_mut();
        content.font_family = family.to_string();
        content.anonymous.clone()
    };
    for text in &anonymous {
        text::set_font_family(text, family);
    }
}

/// Regroups when a style change moves this element, or its children, in or out of a line.
pub fn style_synced(el: &Element, dirty: u128) {
    if el.imp().blockified.get() && !runs::is_blockified(el.style().0) {
        el.imp().blockified.set(false);
    }
    if let Some(container) = el.imp().container.upgrade() {
        if el.imp().signature.get() != signature(el) {
            queue(&container);
            if let Some(host) = positioning::parent_of(el.upcast_ref()).and_downcast::<Element>() {
                if !host.lays_out_children() {
                    text::request_rebuild(&host);
                    host.mark_children_dirty();
                }
            }
        }
    }
    let anonymous = {
        let content = el.imp().content.borrow();
        if content.items.is_empty() {
            return;
        }
        if content.layout != layout_of(el) {
            drop(content);
            queue(el);
            el.imp().content.borrow().anonymous.clone()
        } else {
            content.anonymous.clone()
        }
    };
    for text in &anonymous {
        if runs::copy_text_style(el.style().0, engine::style_mut(&text.node())) {
            text.style_synced(dirty);
        }
    }
}

/// Places `el` again in the element it was written in.
pub fn requeue(el: &Element) {
    if let Some(container) = el.imp().container.upgrade() {
        queue(&container);
    }
}

fn queue(el: &Element) {
    if std::mem::replace(&mut el.imp().content.borrow_mut().queued, true) {
        return;
    }
    PENDING.with(|p| p.borrow_mut().push(el.downgrade()));
    schedule();
}

pub fn schedule() {
    if !SCHEDULED.with(|s| s.replace(true)) {
        // ahead of GTK's own layout
        glib::idle_add_local_full(glib::Priority::HIGH_IDLE, || {
            SCHEDULED.with(|s| s.set(false));
            flush();
            glib::ControlFlow::Break
        });
    }
}

pub fn flush() {
    loop {
        let pending = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
        for el in pending.iter().filter_map(glib::WeakRef::upgrade) {
            apply(&el);
        }
        let restacked = stacking::flush();
        if !positioning::flush() && !restacked && pending.is_empty() {
            return;
        }
    }
}

fn blockify(items: &[Item], as_items: bool) {
    for child in items.iter().filter_map(Item::element).filter(is_plain_text) {
        let done = child.imp().blockified.get();
        let changed = if as_items {
            !done && runs::blockify(engine::style_mut(&child.node()))
        } else {
            done && runs::unblockify(engine::style_mut(&child.node()))
        };
        child.imp().blockified.set(if as_items { done || changed } else { false });
        if changed {
            text::request_rebuild(&child);
        }
    }
}

fn entry_of(item: &Item, in_button: bool) -> Entry {
    match item {
        Item::Run(run) | Item::Break(_, run) => Entry::Run(run.clone()),
        Item::Widget(widget) => match Element::from_widget(widget) {
            Some(el)
                if is_plain_text(&el)
                    && !is_out_of_flow(widget)
                    && (in_button || joins_text(&el)) =>
            {
                Entry::Text(el)
            }
            _ => Entry::Box(positioning::placed(widget)),
        },
    }
}

fn new_anonymous(el: &Element) -> Element {
    let text = Element::new(Kind::Text);
    if let Some(state) = text.text_state_mut().as_mut() {
        state.is_anonymous = true;
        state.font_family = el.imp().content.borrow().font_family.clone();
    }
    engine::mason().set_anonymous(text.node().id(), true);
    runs::copy_text_style(el.style().0, engine::style_mut(&text.node()));
    text
}

fn apply(el: &Element) {
    let (items, mut spare) = {
        let mut content = el.imp().content.borrow_mut();
        content.queued = false;
        content.layout = layout_of(el);
        (content.items.clone(), std::mem::take(&mut content.anonymous))
    };
    items.iter().filter_map(Item::widget).for_each(positioning::sync);
    let is_text = el.kind().is_text();
    let (lays_out_items, grouping) = layout_of(el);
    let itemized = is_text && lays_out_items && items.iter().any(|i| matches!(i, Item::Widget(_)));
    let hosts = is_text && !itemized;
    if el.imp().itemized.replace(itemized) != itemized {
        el.mark_children_dirty();
    }

    blockify(&items, !hosts && grouping == Grouping::Items);
    for child in items.iter().filter_map(Item::element) {
        child.imp().signature.set(signature(&child));
    }

    let mut groups = Vec::new();
    if hosts {
        groups.resize(items.len(), -1);
    } else {
        let flows: Vec<Flow> = items
            .iter()
            .map(|item| match item {
                Item::Run(_) => Flow::Run,
                Item::Break(..) => Flow::Break,
                Item::Widget(_) => item.element().map_or(Flow::Block, |c| runs::flow_of(c.style().0)),
            })
            .collect();
        runs::plan(grouping, &flows, &mut groups);
    }

    let mut members: Vec<Vec<Entry>> = Vec::new();
    for (item, &group) in items.iter().zip(&groups) {
        if group >= 0 {
            members.resize_with(members.len().max(group as usize + 1), Vec::new);
            members[group as usize].push(entry_of(item, false));
        }
    }
    let texts = assign(el, &members, &mut spare);

    if is_text {
        let own: Vec<Entry> = if hosts {
            let in_button = el.kind() == Kind::Button;
            items.iter().map(|i| entry_of(i, in_button)).collect()
        } else {
            Vec::new()
        };
        text::release_entries(el, &own);
        spare.iter().for_each(|text| text::release_entries(text, &[]));
        texts.iter().zip(&members).for_each(|(text, m)| text::release_entries(text, m));
        text::set_entries(el, own);
    } else {
        spare.iter().for_each(|text| text::release_entries(text, &[]));
        texts.iter().zip(&members).for_each(|(text, m)| text::release_entries(text, m));
    }
    for text in &spare {
        el.remove_child(text.upcast_ref());
    }
    for (text, entries) in texts.iter().zip(members) {
        text::set_entries(text, entries);
    }

    if !hosts {
        place(el, &items, &groups, &texts);
    }
    let removed = {
        let mut content = el.imp().content.borrow_mut();
        content.anonymous = texts;
        std::mem::take(&mut content.removed)
    };
    if removed {
        crate::aria::content_changed(el);
    }
    if let Some(container) = el.imp().container.upgrade() {
        if el.imp().signature.get() != signature(el) {
            queue(&container);
        }
    }
}

/// An anonymous text per group: the one that already holds a member where there is one.
fn assign(el: &Element, members: &[Vec<Entry>], spare: &mut Vec<Element>) -> Vec<Element> {
    let mut texts: Vec<Option<Element>> = members
        .iter()
        .map(|entries| {
            let at = spare.iter().position(|text| text::holds_any(text, entries))?;
            Some(spare.remove(at))
        })
        .collect();
    for text in texts.iter_mut().filter(|t| t.is_none()) {
        *text = Some(spare.pop().unwrap_or_else(|| new_anonymous(el)));
    }
    texts.into_iter().flatten().collect()
}

fn previous(widget: &gtk::Widget) -> Option<gtk::Widget> {
    let mut sibling = widget.prev_sibling();
    while let Some(s) = sibling {
        if !is_internal(&s) {
            return Some(s);
        }
        sibling = s.prev_sibling();
    }
    None
}

fn place(el: &Element, items: &[Item], groups: &[i32], texts: &[Element]) {
    order::restore(el);
    let parent = el.upcast_ref::<gtk::Widget>();
    let mut after: Option<gtk::Widget> = None;
    let mut last_group = -1;
    let mut moved = false;
    for (item, &group) in items.iter().zip(groups) {
        let widget = if group >= 0 {
            if group == last_group {
                continue;
            }
            last_group = group;
            texts[group as usize].clone().upcast()
        } else if let Some(widget) = item.placed() {
            widget
        } else {
            continue;
        };
        let here = widget.parent().as_ref() == Some(parent);
        if !here || previous(&widget) != after {
            if !here {
                Element::release_widget(&widget);
            }
            widget.insert_after(el, after.as_ref());
            if let Some(child) = element_of(&widget) {
                child.invalidate_layout();
            }
            moved = true;
        }
        after = Some(widget);
    }
    if moved {
        el.mark_children_dirty();
        crate::details::child_added(el);
    }
}

/// Regroups when a NativeScript or GTK widget became fixed, or no longer is.
pub fn foreign_synced(widget: &gtk::Widget) {
    if positioning::is_fixed(widget) != positioning::stand_in(widget).is_some() {
        if let Some(container) = container_of(widget.upcast_ref()) {
            queue(&container);
        }
    }
}
