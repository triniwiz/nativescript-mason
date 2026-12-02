//! A minimal XML reader: the element tree under the first top-level `<svg>`, its ids and its `<style>` text.

use super::lexical::trim_space;
use crate::css::path::is_wsp;
use std::borrow::Cow;
use std::collections::HashMap;

/// The name of a character data node.
pub(super) const TEXT_NODE: &str = "#text";

/// Elements whose character data is text content.
const TEXT_CONTENT_TAGS: [&str; 3] = ["text", "tspan", "a"];

pub(super) struct Node {
    pub name: String,
    pub attrs: HashMap<String, String>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Character data, for a `#text` node.
    pub text: String,
}

impl Node {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.get(k).map(String::as_str)
    }

    pub fn href(&self) -> Option<&str> {
        self.attr("href").or_else(|| self.attr("xlink:href")).map(trim_space)
    }
}

pub(super) struct Tree {
    /// All elements; the root `<svg>` is first.
    pub nodes: Vec<Node>,
    pub ids: HashMap<String, usize>,
    pub css: String,
}

impl Tree {
    pub const ROOT: usize = 0;

    pub fn node(&self, i: usize) -> &Node {
        &self.nodes[i]
    }

    /// The element with `id`.
    pub fn by_id(&self, id: &str) -> Option<usize> {
        self.ids.get(id).copied()
    }
}

/// Attributes of one start tag (after its name), entity-decoded; a repeated name keeps the last value.
pub(super) fn parse_attributes(tag: &str) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    let b = tag.as_bytes();
    let n = b.len();
    let mut i = 0;
    while i < n {
        while i < n && (is_wsp(b[i]) || b[i] == b'/') {
            i += 1;
        }
        let name_start = i;
        while i < n && !is_wsp(b[i]) && b[i] != b'=' && b[i] != b'/' && b[i] != b'>' {
            i += 1;
        }
        if i == name_start {
            i += 1;
            continue;
        }
        let name = &tag[name_start..i];
        while i < n && is_wsp(b[i]) {
            i += 1;
        }
        if i >= n || b[i] != b'=' {
            attrs.insert(name.to_string(), String::new());
            continue;
        }
        i += 1;
        while i < n && is_wsp(b[i]) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let q = b[i];
        let value = if q == b'"' || q == b'\'' {
            let end = tag[i + 1..].find(q as char).map_or(n, |k| i + 1 + k);
            let v = &tag[i + 1..end];
            i = end + 1;
            v
        } else {
            let start = i;
            while i < n && !is_wsp(b[i]) && b[i] != b'>' {
                i += 1;
            }
            &tag[start..i]
        };
        attrs.insert(name.to_string(), decode_entities(value).into_owned());
    }
    attrs
}

/// The five XML entities and numeric character references; anything else stays as written.
pub(super) fn decode_entities(v: &str) -> Cow<'_, str> {
    if !v.contains('&') {
        return Cow::Borrowed(v);
    }
    let mut out = String::with_capacity(v.len());
    let mut rest = v;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let rep = after.find(';').filter(|semi| *semi > 0).and_then(|semi| {
            let ent = &after[1..semi];
            let c = match ent {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let code = if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                        i32::from_str_radix(hex, 16).ok()?
                    } else {
                        ent.strip_prefix('#')?.parse::<i32>().ok()?
                    };
                    char::from_u32(u32::try_from(code).ok()?)?
                }
            };
            Some((c, semi))
        });
        match rep {
            Some((c, semi)) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

struct TreeBuilder {
    nodes: Vec<Node>,
    /// Open elements; `None` for elements skipped before the root.
    stack: Vec<Option<usize>>,
}

impl TreeBuilder {
    /// Character data inside text content, merged into one `#text` node per run.
    fn append_text(&mut self, text: &str) {
        let Some(Some(p)) = self.stack.last().copied() else { return };
        if text.is_empty() || !TEXT_CONTENT_TAGS.contains(&self.nodes[p].name.as_str()) {
            return;
        }
        if let Some(&last) = self.nodes[p].children.last() {
            if self.nodes[last].name == TEXT_NODE {
                self.nodes[last].text.push_str(text);
                return;
            }
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            name: TEXT_NODE.to_string(),
            attrs: HashMap::new(),
            parent: Some(p),
            children: Vec::new(),
            text: text.to_string(),
        });
        self.nodes[p].children.push(id);
    }
}

/// The element tree under the first top-level `<svg>`; `None` without one.
pub(super) fn build_tree(svg: &str) -> Option<Tree> {
    let mut t = TreeBuilder { nodes: Vec::new(), stack: Vec::new() };
    let mut ids = HashMap::new();
    let mut css = String::new();
    let b = svg.as_bytes();
    let n = svg.len();
    let find = |pat: &str, from: usize| svg[from..].find(pat).map(|k| from + k);
    let mut i = 0;
    while i < n {
        let Some(lt) = find("<", i) else { break };
        if lt > i {
            t.append_text(&decode_entities(&svg[i..lt]));
        }
        let at = &svg[lt..];
        if at.starts_with("<!--") {
            i = find("-->", lt + 4).map_or(n, |e| e + 3);
            continue;
        }
        if at.starts_with("<![CDATA[") {
            let end = find("]]>", lt + 9);
            t.append_text(&svg[lt + 9..end.unwrap_or(n)]);
            i = end.map_or(n, |e| e + 3);
            continue;
        }
        if at.starts_with("<?") || at.starts_with("<!") {
            i = find(">", lt + 2).map_or(n, |e| e + 1);
            continue;
        }
        // The tag end, skipping quoted attribute values.
        let mut j = lt + 1;
        let mut quote = 0u8;
        while j < n {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        if j >= n {
            break;
        }
        let body = &svg[lt + 1..j];
        i = j + 1;

        let root_open = !t.nodes.is_empty();
        if body.starts_with('/') {
            if let Some(top) = t.stack.pop() {
                if root_open && top == Some(Tree::ROOT) {
                    break;
                }
            }
            continue;
        }
        let self_closing = body.ends_with('/');
        let name_end = body.find(|c: char| c.is_ascii() && (is_wsp(c as u8) || c == '/')).unwrap_or(body.len());
        let qualified = &body[..name_end];
        let name = qualified.split_once(':').map_or(qualified, |(_, local)| local);

        if !root_open && (name != "svg" || !t.stack.is_empty()) {
            if !self_closing {
                t.stack.push(None);
            }
            continue;
        }
        let parent = t.stack.last().copied().flatten();
        let id = t.nodes.len();
        let attrs = parse_attributes(&body[name_end..]);
        if let Some(key) = attrs.get("id").map(|v| trim_space(v)).filter(|v| !v.is_empty()) {
            ids.entry(key.to_string()).or_insert(id);
        }
        t.nodes.push(Node { name: name.to_string(), attrs, parent, children: Vec::new(), text: String::new() });
        if let Some(p) = parent {
            t.nodes[p].children.push(id);
        }
        if name == "style" && !self_closing {
            let end = find("</style", i).unwrap_or(n);
            let sheet = svg[i..end].replace("<![CDATA[", "").replace("]]>", "").replace("<!--", "").replace("-->", "");
            css.push_str(&decode_entities(&sheet));
            css.push('\n');
            i = find(">", end).map_or(n, |e| e + 1);
            continue;
        }
        if self_closing {
            if id == Tree::ROOT {
                break;
            }
        } else {
            t.stack.push(Some(id));
        }
    }
    if t.nodes.is_empty() {
        return None;
    }
    Some(Tree { nodes: t.nodes, ids, css })
}
