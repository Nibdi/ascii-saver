//! Which monitors show the screensaver: the tick-box list logic.

/// Tick or untick monitor `id`. `saved` empty means every monitor is ticked.
/// Returns empty when every connected monitor is ticked and no disconnected
/// one is saved, so monitors added later show the screensaver too. The last
/// ticked monitor cannot be unticked (empty would mean "all").
pub fn toggle(saved: &[String], connected: &[String], id: &str, on: bool) -> Vec<String> {
    let same = |a: &String, b: &str| a.eq_ignore_ascii_case(b);
    let mut sel: Vec<String> = if saved.is_empty() { connected.to_vec() } else { saved.to_vec() };
    if on {
        if !sel.iter().any(|s| same(s, id)) {
            sel.push(id.to_string());
        }
    } else {
        let rest: Vec<String> = sel.iter().filter(|s| !same(s, id)).cloned().collect();
        if rest.is_empty() {
            return sel;
        }
        sel = rest;
    }
    let all_connected = connected.iter().all(|c| sel.iter().any(|s| same(s, c)));
    let only_connected = sel.iter().all(|s| connected.iter().any(|c| same(s, c)));
    if all_connected && only_connected { Vec::new() } else { sel }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn untick_from_all() {
        assert_eq!(toggle(&[], &v(&["A", "B", "C"]), "B", false), v(&["A", "C"]));
    }

    #[test]
    fn tick_all_gives_empty() {
        assert_eq!(toggle(&v(&["A"]), &v(&["A", "B"]), "B", true), Vec::<String>::new());
    }

    #[test]
    fn keeps_disconnected() {
        assert_eq!(toggle(&v(&["A", "X"]), &v(&["A", "B"]), "B", true), v(&["A", "X", "B"]));
    }

    #[test]
    fn cannot_untick_last() {
        // An empty list means "all", so the last ticked monitor stays ticked.
        assert_eq!(toggle(&v(&["A"]), &v(&["A", "B"]), "A", false), v(&["A"]));
    }

    #[test]
    fn retick_returns_to_all() {
        let one_off = toggle(&[], &v(&["A", "B"]), "A", false);
        assert_eq!(toggle(&one_off, &v(&["A", "B"]), "A", true), Vec::<String>::new());
    }
}
