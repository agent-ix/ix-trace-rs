//! Fixture: tagged tests in files that `#[path]` brings in.

#[path = "../other/outside.rs"]
mod renamed;

mod wrapper {
    #[path = "../../extra/inner.rs"]
    mod inline_child;
}

#[cfg_attr(test, path = "../other/switched.rs")]
mod platform;
