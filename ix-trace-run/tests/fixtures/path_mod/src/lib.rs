//! Fixture: tagged tests in files that `#[path]` brings in.

#[path = "../other/outside.rs"]
mod renamed;

mod wrapper {
    #[path = "../../extra/inner.rs"]
    mod inline_child;
}

#[cfg_attr(test, cfg_attr(all(), path = "../other/switched.rs"))]
mod platform;

// This inactive alias must not strip the real inline module from nested::deeper.
#[cfg(any())]
mod renamed {
    #[path = "../../other/outside.rs"]
    mod nested;
}

// A source walk sees both edges even though rustc disables them.
#[cfg(any())]
#[path = "lib.rs"]
mod cycle_a;
#[cfg(any())]
#[path = "./lib.rs"]
mod cycle_b;
