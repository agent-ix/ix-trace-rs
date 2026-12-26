//! Fixture: tagged tests in files that `#[path]` brings in.

#[path = "../other/outside.rs"]
mod renamed;

mod wrapper {
    #[path = "../../extra/inner.rs"]
    mod inline_child;
}

#[cfg_attr(test, path = "../other/switched.rs")]
mod platform;

// A source walk sees both edges even though rustc disables them.
#[cfg(any())]
#[path = "lib.rs"]
mod cycle_a;
#[cfg(any())]
#[path = "./lib.rs"]
mod cycle_b;
