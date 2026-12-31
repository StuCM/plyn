//! Reflex: the Kids page's hello, by name when a grown-up has put names in Settings.
use plx_os::i18n::msg;
use std::ffi::CString;

/// The ways to greet `names`, the fullest first, each shorter than the one before.
fn ways(names: &[String]) -> Vec<String> {
    let mut ways = match names {
        [] => vec![],
        [only] => vec![msg::reflex_kids_hello_one(only)],
        [first @ .., last] => vec![msg::reflex_kids_hello_all(last, &first.join(", "))],
    };
    ways.extend((1..names.len()).rev().map(|n| msg::reflex_kids_hello_more((names.len() - n) as i64, &names[..n].join(", "))));
    ways.push(msg::reflex_kids_hello().to_owned());
    ways
}

/// The fullest greeting `fits` says yes to; a plain hello if none.
pub(super) fn greeting(names: &[String], fits: impl Fn(&str) -> bool) -> CString {
    let mut ways = ways(names);
    let at = ways.iter().position(|way| fits(way)).unwrap_or(ways.len() - 1);
    CString::new(ways.swap_remove(at)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(names: &[&str], room: usize) -> String {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        greeting(&names, |way| way.chars().count() <= room).into_string().unwrap()
    }

    #[test]
    fn everyone_is_greeted_by_name() {
        assert_eq!(hello(&[], 99), "Hello!");
        assert_eq!(hello(&["Ann"], 99), "Hello Ann!");
        assert_eq!(hello(&["Ann", "Bea"], 99), "Hello Ann and Bea!");
        assert_eq!(hello(&["Ann", "Bea", "Cal"], 99), "Hello Ann, Bea and Cal!");
    }

    #[test]
    fn a_greeting_too_long_for_the_line_names_fewer() {
        assert_eq!(hello(&["Ann", "Bea", "Cal", "Dee"], 28), "Hello Ann, Bea, Cal and Dee!");
        assert_eq!(hello(&["Ann", "Bea", "Cal", "Dee"], 26), "Hello Ann, Bea and 2 more!");
        assert_eq!(hello(&["Ann", "Bea", "Cal", "Dee"], 21), "Hello Ann and 3 more!");
        assert_eq!(hello(&["Ann", "Bea", "Cal", "Dee"], 10), "Hello!");
        assert_eq!(hello(&["Ann"], 0), "Hello!");
    }
}
