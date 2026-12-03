//! Windows screensaver arguments: `/s` run, `/c` or `/c:HWND` configure,
//! `/p HWND` preview, nothing = configure. Case does not matter, `-` works
//! like `/`.

#[derive(Debug, PartialEq)]
pub enum ScrMode {
    Run,
    Configure,
    Preview,
}

/// The mode for these arguments (program name left out), or None when they
/// are not screensaver arguments (like `--settings`).
pub fn parse_scr_args(args: &[String]) -> Option<ScrMode> {
    let Some(first) = args.first() else {
        return Some(ScrMode::Configure);
    };
    let rest = first.strip_prefix('/').or_else(|| first.strip_prefix('-'))?;
    // "/c:1234" and "/p:1234" carry the window handle after a colon.
    let flag = rest.split(':').next().unwrap_or("").to_ascii_lowercase();
    match flag.as_str() {
        "s" => Some(ScrMode::Run),
        "c" => Some(ScrMode::Configure),
        "p" => Some(ScrMode::Preview),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &[&str]) -> Option<ScrMode> {
        parse_scr_args(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn run_forms() {
        assert_eq!(parse(&["/s"]), Some(ScrMode::Run));
        assert_eq!(parse(&["/S"]), Some(ScrMode::Run));
        assert_eq!(parse(&["-s"]), Some(ScrMode::Run));
    }

    #[test]
    fn configure_forms() {
        assert_eq!(parse(&["/c"]), Some(ScrMode::Configure));
        assert_eq!(parse(&["/C:1234"]), Some(ScrMode::Configure));
        assert_eq!(parse(&[]), Some(ScrMode::Configure));
    }

    #[test]
    fn preview_forms() {
        assert_eq!(parse(&["/p", "1234"]), Some(ScrMode::Preview));
        assert_eq!(parse(&["/P:1234"]), Some(ScrMode::Preview));
    }

    #[test]
    fn other_flags_are_not_scr() {
        assert_eq!(parse(&["--settings"]), None);
        assert_eq!(parse(&["/x"]), None);
    }
}
