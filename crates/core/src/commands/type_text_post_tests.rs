use super::{MAX_POSTED_CHARS, check_text};

#[test]
fn plain_text_in_any_script_is_accepted() {
    assert!(check_text("slipwing 后台测试 123").is_ok());
    assert!(check_text("emoji 😀 ok").is_ok());
}

#[test]
fn a_line_break_is_refused_because_it_would_press_enter() {
    for text in ["one\ntwo", "one\rtwo", "one\r\ntwo", "trailing\n"] {
        let error = check_text(text).expect_err("line break");
        assert!(error.to_string().contains("Enter"), "{error}");
    }
}

#[test]
fn empty_and_overlong_text_are_refused() {
    assert!(check_text("").is_err());
    assert!(check_text(&"字".repeat(MAX_POSTED_CHARS)).is_ok());
    assert!(check_text(&"字".repeat(MAX_POSTED_CHARS + 1)).is_err());
}
