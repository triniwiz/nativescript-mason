//! The app's font files, each known to the text engine under a name of its own.

use rustybuzz::ttf_parser::{name_id, Face};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};

#[link(name = "fontmanager")]
extern "C" {
    fn fm_face_set_match(font: *const c_char, text: *const c_char) -> *mut c_void;
    fn fm_face_list_size(list: *const c_void) -> usize;
    fn fm_face_list_get(list: *const c_void, index: usize) -> *mut c_void;
    fn fm_face_list_free(list: *mut c_void);
    fn fm_face_path(face: *const c_void) -> *const c_char;
    fn fm_family_exists(family: *const c_char) -> bool;
    fn fm_is_generic_family(family: *const c_char) -> bool;
}

struct Font {
    path: String,
    name: String,
    families: Vec<String>,
    weight: i32,
    italic: bool,
}

type Key = (String, i32, bool);

thread_local! {
    static FOLDER: RefCell<Vec<Font>> = const { RefCell::new(Vec::new()) };
    static RESOLVED: RefCell<HashMap<Key, String>> = RefCell::new(HashMap::new());
}

pub fn changed() {
    RESOLVED.with(|r| r.borrow_mut().clear());
}

fn read(path: &std::path::Path) -> Option<Font> {
    let data = std::fs::read(path).ok()?;
    let face = Face::parse(&data, 0).ok()?;
    let names = face
        .names()
        .into_iter()
        .filter(|n| [name_id::FAMILY, name_id::TYPOGRAPHIC_FAMILY].contains(&n.name_id));
    Some(Font {
        path: path.to_str()?.to_string(),
        name: path.file_stem()?.to_str()?.to_lowercase(),
        families: names
            .filter_map(|n| n.to_string())
            .map(|n| n.to_lowercase())
            .collect(),
        weight: face.weight().to_number() as i32,
        italic: face.is_italic(),
    })
}

pub fn add_folder(folder: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    FOLDER.with(|f| {
        f.borrow_mut()
            .extend(entries.flatten().filter_map(|e| read(&e.path())))
    });
    changed();
    true
}

fn in_folder(family: &str, weight: i32, italic: bool) -> Option<String> {
    let family = family.to_lowercase();
    FOLDER.with(|f| {
        let fonts = f.borrow();
        let distance = |font: &&Font| {
            (font.weight - weight).abs() + if font.italic == italic { 0 } else { 1000 }
        };
        let by_family = || {
            fonts
                .iter()
                .filter(|f| f.families.contains(&family))
                .min_by_key(distance)
        };
        fonts
            .iter()
            .find(|f| f.name == family)
            .or_else(by_family)
            .map(|f| f.path.clone())
    })
}

pub fn path(family: &str, weight: i32, italic: bool) -> Option<String> {
    let style = if italic { "italic " } else { "" };
    let font = CString::new(format!(
        "{style}{weight} 16px \"{}\"",
        family.replace('"', "")
    ))
    .ok()?;
    let loaded = unsafe {
        let list = fm_face_set_match(font.as_ptr(), std::ptr::null());
        let count = if list.is_null() {
            0
        } else {
            fm_face_list_size(list)
        };
        let paths = (0..count).map(|i| fm_face_path(fm_face_list_get(list, i)));
        let found = paths
            .filter(|p| !p.is_null())
            .map(|p| CStr::from_ptr(p).to_string_lossy().into_owned())
            .find(|p| !p.is_empty());
        if !list.is_null() {
            fm_face_list_free(list);
        }
        found
    };
    loaded.or_else(|| in_folder(family, weight, italic))
}

fn resolve_uncached(families: &str, weight: i32, italic: bool) -> String {
    for family in families.split(',') {
        let family = family.trim().trim_matches(['"', '\'']);
        if let Some(path) = path(family, weight, italic) {
            if let Some(name) = gtk::pango::add_font_file(&path) {
                return name;
            }
        }
        let Ok(name) = CString::new(family) else {
            continue;
        };
        if unsafe { fm_family_exists(name.as_ptr()) || fm_is_generic_family(name.as_ptr()) } {
            return super::resolve_known(family, weight, italic);
        }
    }
    "sans-serif".into()
}

/// The family the text engine knows for a CSS font-family list.
pub fn resolve(families: &str, weight: i32, italic: bool) -> String {
    let key = (families.to_string(), weight, italic);
    if let Some(name) = RESOLVED.with(|r| r.borrow().get(&key).cloned()) {
        return name;
    }
    let name = resolve_uncached(families, weight, italic);
    RESOLVED.with(|r| r.borrow_mut().insert(key, name.clone()));
    name
}
