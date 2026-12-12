//! Tests of `terminal_link.rs`.

use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

#[test]
fn any_character_of_an_address_finds_it() {
    let line = chars("see https://example.com/a?b=1 now");

    for column in 4..29 {
        assert_eq!(
            at(&line, column).as_deref(),
            Some("https://example.com/a?b=1"),
            "column {column}"
        );
    }
}

#[test]
fn text_around_the_address_finds_nothing() {
    let line = chars("see https://example.com/a now");

    assert_eq!(at(&line, 0), None);
    assert_eq!(at(&line, 3), None);
    assert_eq!(at(&line, 25), None);
    assert_eq!(at(&line, 99), None);
}

#[test]
fn punctuation_after_the_address_is_not_part_of_it() {
    assert_eq!(
        at(&chars("go to http://a.example/x."), 10).as_deref(),
        Some("http://a.example/x")
    );
    assert_eq!(
        at(&chars("(see http://a.example/x)"), 8).as_deref(),
        Some("http://a.example/x")
    );
}

#[test]
fn brackets_inside_the_address_stay() {
    assert_eq!(
        at(&chars("http://a.example/w_(x)"), 3).as_deref(),
        Some("http://a.example/w_(x)")
    );
}

#[test]
fn quotes_end_the_address() {
    assert_eq!(
        at(&chars("<a href=\"http://a.example/x\">"), 12).as_deref(),
        Some("http://a.example/x")
    );
}

#[test]
fn a_scheme_alone_or_another_scheme_is_no_address() {
    assert_eq!(at(&chars("http:// x"), 2), None);
    assert_eq!(at(&chars("ftp://a.example"), 6), None);
    assert_eq!(at(&chars("javascript:alert(1)"), 3), None);
}
