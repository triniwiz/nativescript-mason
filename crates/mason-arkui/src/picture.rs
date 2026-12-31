//! What a widget draws, divided between its own node and its children's.

use crate::graphene::{Matrix, Rect};
use crate::gsk::RoundedRect;
use crate::ops::{Backdrop, Layer, Op};
use crate::platform::{self, density, Node};
use crate::sys::*;
use crate::widget::{redraw, register_draw, state, Widget, WidgetExt};
use std::fmt::Write;
use std::rc::Rc;

#[derive(Clone, Default, PartialEq)]
pub enum Clip {
    #[default]
    None,
    Box,
    /// SVG path commands, in px.
    Path(String),
}

#[derive(Default)]
pub struct Picture {
    pub back: Rc<Vec<Op>>,
    pub front: Rc<Vec<Op>>,
    pub children: Vec<Widget>,
    backdrop: Option<Backdrop>,
    clip: Clip,
    /// Between the node and the children's, while they are clipped.
    clip_node: Option<Node>,
    is_clip_used: bool,
    shown: Vec<Node>,
    draws: u32,
}

impl Picture {
    fn holder(&self, widget: &Widget) -> Node {
        self.clip_node
            .filter(|_| self.is_clip_used)
            .unwrap_or_else(|| widget.node())
    }

    /// Takes a child's node out before the child goes elsewhere.
    pub fn remove(&mut self, child: &Widget) {
        let node = child.node();
        if let Some(at) = self.shown.iter().position(|n| *n == node) {
            self.shown.remove(at);
            unsafe {
                let holder = node!(getParent(node));
                node!(removeChild(holder, node));
            }
        }
        self.children.retain(|c| c != child);
    }

    pub fn dispose(&mut self) {
        if let Some(node) = self.clip_node.take() {
            unsafe { node!(disposeNode(node)) };
        }
    }
}

fn is_drawing(op: &Op) -> bool {
    !matches!(
        op,
        Op::Save
            | Op::Restore
            | Op::Concat(_)
            | Op::ClipRect(_)
            | Op::ClipRounded(_)
            | Op::ClipOut(_)
            | Op::ClipPath(_)
            | Op::Layer(_)
            | Op::Child(_)
            | Op::Backdrop(_)
    )
}

/// Replaces children with what they draw themselves.
pub fn expand(ops: Vec<Op>, flattens: bool) -> Vec<Op> {
    if !ops.iter().any(|op| matches!(op, Op::Child(_))) {
        return ops;
    }
    let mut out = Vec::with_capacity(ops.len());
    for op in ops {
        let Op::Child(child) = op else {
            out.push(op);
            continue;
        };
        let s = state(&child);
        if flattens {
            s.is_flattened.set(true);
        }
        let known = s.flat.borrow().clone().filter(|_| flattens);
        let drawn = known.unwrap_or_else(|| {
            let drawn = Rc::new(expand(child.record(), flattens));
            if flattens {
                s.flat.replace(Some(drawn.clone()));
            }
            drawn
        });
        if drawn.is_empty() {
            continue;
        }
        let opacity = child.opacity();
        out.push(Op::Save);
        out.push(Op::Concat(s.transform.get().flat()));
        if opacity < 1.0 {
            out.push(Op::Layer(Layer {
                alpha: Some(opacity as f32),
                ..Layer::default()
            }));
        }
        out.push(Op::List(drawn));
        if opacity < 1.0 {
            out.push(Op::Restore);
        }
        out.push(Op::Restore);
    }
    out
}

/// Children that keep nodes of their own have to be under nothing but clips.
fn clip_of(open: &[Vec<Op>], size: (f32, f32)) -> Option<Clip> {
    let mut m = Matrix::IDENTITY;
    let mut area = Rect::new(0.0, 0.0, 0.0, 0.0);
    let mut is_clipped = false;
    let mut rounded: Option<RoundedRect> = None;
    for op in open.iter().flatten() {
        match op {
            Op::Save => {}
            Op::Concat(next) => m = Matrix::from_flat(*next).then(&m),
            Op::ClipRect(_) | Op::ClipRounded(_) if !m.is_translation() => return None,
            Op::ClipRect(r) => {
                let r = m.transform_bounds(r);
                area = if is_clipped {
                    area.intersection(&r).unwrap_or_default()
                } else {
                    r
                };
                is_clipped = true;
            }
            Op::ClipRounded(r) => {
                let mut r = *r;
                r.offset(m.map(0.0, 0.0).x(), m.map(0.0, 0.0).y());
                if rounded.replace(r).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if m != Matrix::IDENTITY {
        return None;
    }
    let covers = |outer: &Rect, inner: &Rect| outer.union(inner) == *outer;
    Some(match rounded {
        None if !is_clipped => Clip::None,
        None if area == Rect::new(0.0, 0.0, size.0, size.1) => Clip::Box,
        None => Clip::Path(path_of(&RoundedRect::from_rect(area, 0.0))),
        Some(r) if !is_clipped || covers(&area, r.bounds()) => Clip::Path(path_of(&r)),
        Some(_) => return None,
    })
}

fn path_of(r: &RoundedRect) -> String {
    let d = density();
    let b = r.bounds();
    let (l, t, right, bottom) = (b.x() * d, b.y() * d, b.right() * d, b.bottom() * d);
    let [tl, tr, br, bl] = r.corner().map(|c| (c.width() * d, c.height() * d));
    let mut out = String::new();
    let _ = write!(out, "M{} {}L{} {}", l + tl.0, t, right - tr.0, t);
    let mut corner = |c: (f32, f32), x: f32, y: f32, to: Option<(f32, f32)>| {
        if c.0 > 0.0 && c.1 > 0.0 {
            let _ = write!(out, "A{} {} 0 0 1 {x} {y}", c.0, c.1);
        }
        if let Some((x, y)) = to {
            let _ = write!(out, "L{x} {y}");
        }
    };
    corner(tr, right, t + tr.1, Some((right, bottom - br.1)));
    corner(br, right - br.0, bottom, Some((l + bl.0, bottom)));
    corner(bl, l, bottom - bl.1, Some((l, t + tl.1)));
    corner(tl, l + tl.0, t, None);
    out.push('Z');
    out
}

/// Divides what `widget` recorded; it draws all inside it when children are in groups nodes can't be in.
pub fn split(widget: &Widget, ops: Vec<Op>) -> Picture {
    let size = state(widget).size.get();
    let mut next = Picture::default();
    let mut stack: Vec<Vec<Op>> = vec![Vec::new()];
    let (mut back, mut front) = (Vec::new(), Vec::new());
    let mut clip: Option<Clip> = None;
    let mut fits = true;
    for op in &ops {
        match op {
            Op::Child(child) => {
                let own = clip_of(&stack, size);
                fits &= own.is_some() && child.inner_parent().as_ref() == Some(widget);
                if clip.is_none() {
                    front.extend(stack.iter().flatten().cloned());
                    back.extend(stack[1..].iter().map(|_| Op::Restore));
                    clip = Some(own.clone().unwrap_or_default());
                }
                fits &= own == clip;
                if !next.children.contains(child) {
                    next.children.push(child.clone());
                }
                continue;
            }
            Op::Backdrop(b) => {
                next.backdrop = Some(*b);
                continue;
            }
            Op::Save | Op::Layer(_) => stack.push(vec![op.clone()]),
            Op::Restore => {
                stack.pop();
                if stack.is_empty() {
                    stack.push(Vec::new());
                }
            }
            op if !is_drawing(op) => stack.last_mut().unwrap().push(op.clone()),
            _ => {}
        }
        if clip.is_none() {
            &mut back
        } else {
            &mut front
        }
        .push(op.clone());
    }
    if !fits && next.children.iter().all(Widget::is_paintable) {
        return Picture {
            back: Rc::new(expand(ops, true)),
            backdrop: next.backdrop,
            ..Picture::default()
        };
    }
    let kept = |ops: Vec<Op>| {
        Rc::new(if ops.iter().any(is_drawing) {
            ops
        } else {
            Vec::new()
        })
    };
    Picture {
        back: kept(back),
        front: kept(front),
        clip: clip.unwrap_or_default(),
        ..next
    }
}

pub fn apply(widget: &Widget, next: Picture) {
    let node = widget.node();
    let s = state(widget);
    let mut now = s.picture.borrow_mut();
    let is_changed = |a: &Vec<Op>, b: &Vec<Op>| !(a.is_empty() && b.is_empty());
    let is_dirty = is_changed(&now.back, &next.back) || is_changed(&now.front, &next.front);
    for (ops, kind) in [
        (&next.back, ARKUI_NODE_CUSTOM_EVENT_ON_DRAW),
        (&next.front, ARKUI_NODE_CUSTOM_EVENT_ON_FOREGROUND_DRAW),
    ] {
        if !ops.is_empty() && now.draws & kind == 0 {
            now.draws |= kind;
            register_draw(node, kind);
        }
    }
    (now.back, now.front) = (next.back, next.front);
    now.children = next.children;
    if now.backdrop != next.backdrop {
        now.backdrop = next.backdrop;
        platform::set_backdrop(node, next.backdrop);
    }
    sync_clip(widget, &mut now, next.clip);
    sync_children(widget, &mut now);
    drop(now);
    if is_dirty {
        redraw(node);
    }
}

fn sync_clip(widget: &Widget, now: &mut Picture, clip: Clip) {
    let is_used = clip != Clip::None;
    if is_used != now.is_clip_used {
        let holder = now.holder(widget);
        for shown in now.shown.drain(..) {
            unsafe { node!(removeChild(holder, shown)) };
        }
        let node = *now.clip_node.get_or_insert_with(|| {
            let node = platform::create(ARKUI_NODE_CUSTOM);
            platform::set_i32(
                node,
                NODE_HIT_TEST_BEHAVIOR,
                &[ARKUI_HIT_TEST_MODE_TRANSPARENT as i32],
            );
            node
        });
        unsafe {
            if is_used {
                node!(addChild(widget.node(), node));
            } else {
                node!(removeChild(widget.node(), node));
            }
        }
        now.is_clip_used = is_used;
        now.clip = Clip::None;
    }
    let (Some(node), true) = (now.clip_node, is_used) else {
        return;
    };
    let d = density();
    let (w, h) = state(widget).size.get();
    let (w, h) = ((w * d).round(), (h * d).round());
    platform::set_i32(node, NODE_LAYOUT_RECT, &[0, 0, w as i32, h as i32]);
    if now.clip == clip {
        return;
    }
    match &clip {
        Clip::Path(path) => {
            let values = [
                ArkUI_NumberValue {
                    i32_: ARKUI_CLIP_TYPE_PATH as i32,
                },
                ArkUI_NumberValue { f32_: w },
                ArkUI_NumberValue { f32_: h },
            ];
            platform::set_values(
                node,
                NODE_CLIP_SHAPE,
                &values,
                Some(path),
                std::ptr::null_mut(),
            );
        }
        _ => {
            platform::reset(node, NODE_CLIP_SHAPE);
            platform::set_i32(node, NODE_CLIP, &[1]);
        }
    }
    now.clip = clip;
}

fn sync_children(widget: &Widget, now: &mut Picture) {
    let wanted: Vec<Node> = now.children.iter().map(Widget::node).collect();
    if wanted == now.shown {
        return;
    }
    let holder = now.holder(widget);
    now.shown.retain(|n| {
        let stays = wanted.contains(n);
        if !stays {
            unsafe { node!(removeChild(holder, *n)) };
        }
        stays
    });
    for (at, node) in wanted.iter().enumerate() {
        if now.shown.get(at) == Some(node) {
            continue;
        }
        if let Some(from) = now.shown.iter().position(|n| n == node) {
            now.shown.remove(from);
            unsafe { node!(removeChild(holder, *node)) };
        }
        unsafe { node!(insertChildAt(holder, *node, at as i32)) };
        now.shown.insert(at, *node);
    }
}
