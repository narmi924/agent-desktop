use super::{char_units, is_chromium};

#[test]
fn chromium_and_electron_windows_are_told_apart_from_self_drawn_ones() {
    assert!(is_chromium("Chrome_WidgetWin_1"));
    assert!(is_chromium("Chrome_WidgetWin_0"));
    assert!(!is_chromium("Qt51514QWindowIcon"));
    assert!(!is_chromium("WeChatMainWndForPC"));
    assert!(!is_chromium("Notepad"));
}

#[test]
fn chinese_text_is_one_message_per_character() {
    let units = char_units("后台 a1");
    assert_eq!(units, vec![0x540E, 0x53F0, 0x0020, 0x0061, 0x0031]);
}

#[test]
fn a_character_outside_the_basic_plane_goes_as_its_two_halves_in_order() {
    assert_eq!(char_units("😀"), vec![0xD83D, 0xDE00]);
}
