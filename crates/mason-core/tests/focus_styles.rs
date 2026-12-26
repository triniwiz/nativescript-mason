use mason_core::Mason;

const HOVER: u16 = 1;
const FOCUS: u16 = 4;
const FOCUS_WITHIN: u16 = 8;
const FOCUS_VISIBLE: u16 = 16;

#[test]
fn each_focus_state_has_a_buffer_of_its_own() {
    let mut mason = Mason::new();
    let node = mason.create_node();
    let mut seen = vec![mason.style_data_raw(node.id()).0];
    for flags in [HOVER, FOCUS, FOCUS_WITHIN, FOCUS_VISIBLE] {
        assert!(mason.pseudo_style_data_raw(node.id(), flags).0.is_null());
        let (ptr, len) = mason.pseudo_style_data_raw_mut(node.id(), flags);
        assert!(len > 0, "{flags}");
        assert!(!seen.contains(&(ptr as *const u8)), "{flags}");
        assert_eq!(mason.pseudo_style_data_raw(node.id(), flags), (ptr as *const u8, len));
        seen.push(ptr);
    }
}
