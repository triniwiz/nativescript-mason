//! The menu over selected text after a long touch.

use crate::selection::{copy, select_all};
use gtk::prelude::*;
use gtk::{gdk, glib};

/// `can_copy` is whether something is selected.
pub fn show(window: &gtk::Window, x: f64, y: f64, can_copy: bool) {
    let menu = gtk::Popover::new();
    menu.add_css_class("menu");
    menu.set_has_arrow(false);
    menu.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let items = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let add = |label: &str, enabled: bool, run: fn(&gtk::Window) -> bool| {
        let label = gtk::Label::with_mnemonic(&glib::dgettext(Some("gtk40"), label));
        label.set_xalign(0.0);
        let item = gtk::Button::builder()
            .child(&label)
            .has_frame(false)
            .sensitive(enabled)
            .build();
        let (window, menu) = (window.downgrade(), menu.downgrade());
        item.connect_clicked(move |_| {
            if let Some(menu) = menu.upgrade() {
                menu.popdown();
            }
            if let Some(window) = window.upgrade() {
                run(&window);
            }
        });
        items.append(&item);
    };
    add("_Copy", can_copy, copy);
    add("Select _All", true, select_all);
    menu.set_child(Some(&items));
    menu.set_parent(window);
    menu.connect_closed(|menu| {
        let menu = menu.clone();
        glib::idle_add_local_once(move || menu.unparent());
    });
    menu.popup();
}
