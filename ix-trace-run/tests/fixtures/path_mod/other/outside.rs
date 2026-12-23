use ix_trace_rs::trace;

#[trace("TC-500")]
#[test]
fn off_tree() {}

mod nested {
    use ix_trace_rs::trace;

    #[trace("TC-501")]
    #[test]
    fn deeper() {}
}

mod child;
