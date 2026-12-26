//! FR-006: the runner over fixtures that abort, exit, mis-order attributes or
//! leave records without a test.

mod common;

use std::sync::OnceLock;

use common::{case, cases, cases_named, runner, Run};
use ix_trace_rs::trace;

#[trace("TC-021", "FR-006-AC-8")]
#[test]
fn tc021_an_aborting_binary_loses_no_test() {
    let run = abnormal();
    for (name, id) in [
        ("aborts", "TC-300"),
        ("survivor_a", "TC-302"),
        ("survivor_b", "TC-303"),
    ] {
        let c = case(&run.xml, name);
        assert!(c.contains(&format!("value=\"{id}\"")), "{c}");
    }
    assert!(case(&run.xml, "aborts").contains("<failure"));
    assert_ne!(run.code, Some(0));
}

fn abnormal() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| runner("abnormal", &["--features", "emit"], &[]))
}

#[trace("FR-006-AC-16")]
#[test]
fn a_test_that_exits_zero_is_rerun_alone_and_recorded_failed_never_passed() {
    let run = abnormal();
    assert_eq!(cases(&run.xml).len(), 4, "{}", run.xml);
    let c = case(&run.xml, "exits_zero");
    assert!(
        c.contains("value=\"TC-301\"") && c.contains("<failure"),
        "{c}"
    );
    assert!(
        run.stderr
            .contains("exited 0 when run alone but wrote no log line"),
        "{}",
        run.stderr
    );
    assert!(!case(&run.xml, "survivor_a").contains("<failure"));
}

fn unmatched() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| runner("unmatched", &["--features", "emit"], &[]))
}

#[trace("FR-006-AC-9")]
#[test]
fn a_record_without_a_listed_test_is_reported_and_fails_the_run() {
    let run = unmatched();
    assert_eq!(run.code, Some(1));
    assert!(
        run.stderr.contains("TC-400"),
        "fn-body test: {}",
        run.stderr
    );
    assert!(
        run.stderr.contains("TC-420"),
        "off-prefix test: {}",
        run.stderr
    );
    assert!(case(&run.xml, "fine").contains("value=\"TC-401\""));
    assert!(!case(&run.xml, "outside::off_tree").contains("<property"));
}

#[trace("FR-006-AC-19")]
#[test]
fn two_records_with_one_libtest_name_mark_neither_test() {
    let run = unmatched();
    assert!(run.stderr.contains("ambiguous"), "{}", run.stderr);
    assert!(
        run.stderr.contains("TC-410") && run.stderr.contains("TC-412"),
        "{}",
        run.stderr
    );
    let check = case(&run.xml, "check");
    assert!(!check.contains("<property"), "{check}");
}

fn rstest_tokio() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| runner("rstest_tokio", &["--features", "emit"], &[]))
}

#[trace("FR-006-AC-7")]
#[test]
fn rstest_cases_report_the_source_function_and_a_same_named_module_gets_no_mark() {
    let run = rstest_tokio();
    let params = cases_named(&run.xml, "param");
    assert_eq!(params.len(), 3, "{}", run.xml);
    assert!(params.iter().all(|c| c.contains("value=\"TC-200\"")));
    assert_eq!(params.iter().filter(|c| c.contains("<failure")).count(), 1);
    assert!(case(&run.xml, "plain_tagged").contains("value=\"TC-203\""));
    let inside = case(&run.xml, "plain_tagged::untagged_inside");
    assert!(!inside.contains("<property"), "{inside}");
}

#[trace("FR-006-AC-10", "FR-005-AC-5")]
#[test]
fn a_tokio_test_yields_one_case_with_its_ids_in_either_order() {
    let run = rstest_tokio();
    for (name, id) in [("tokio_above", "TC-201"), ("tokio_below", "TC-202")] {
        let c = case(&run.xml, name);
        assert!(
            c.contains(&format!("value=\"{id}\"")) && !c.contains("<failure"),
            "{c}"
        );
    }
}

#[trace("FR-006-AC-15")]
#[test]
fn a_second_log_line_makes_a_failing_case_and_a_non_zero_exit() {
    let run = runner("dup_log", &["--features", "emit"], &["--test-threads=1"]);
    let c = case(&run.xml, "writes_its_line_twice");
    assert!(
        c.contains("<failure") && c.contains("value=\"TC-600\""),
        "{c}"
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
}

#[trace("FR-006-AC-13")]
#[test]
fn the_rstest_misuse_warning_does_not_change_the_exit_status() {
    let run = runner("misuse", &["--features", "emit"], &[]);
    assert!(
        run.stderr.contains("warning") && run.stderr.contains("case_1"),
        "{}",
        run.stderr
    );
    assert_eq!(run.code, Some(0), "{}", run.stderr);
}

#[trace("FR-006-AC-20")]
#[test]
fn a_harness_false_target_is_run_as_is_and_never_given_list() {
    let run = runner("harness_false", &[], &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stderr.contains("harness = false"), "{}", run.stderr);
    assert!(case(&run.xml, "ordinary").contains("name=\"ordinary\""));
}

#[trace("FR-006-AC-21")]
#[test]
fn a_test_argument_that_list_rejects_is_a_loud_error() {
    let run = runner("harness_false", &[], &["--no-such-flag"]);
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(
        run.stderr.contains("rejected the test arguments"),
        "{}",
        run.stderr
    );
}

#[trace("FR-006-AC-22")]
#[test]
fn test_processes_get_cargos_dylib_search_path() {
    // With `prefer-dynamic` the binary needs libstd from the sysroot, which
    // only the environment `cargo test` sets up can find.
    let dir = tempfile::tempdir().expect("temp dir");
    let output = dir.path().join("result.xml");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ix-trace-run"))
        .arg("--output")
        .arg(&output)
        .arg("--manifest-path")
        .arg(common::manifest("harness_false"))
        .env(
            "CARGO_TARGET_DIR",
            common::target_dir().with_extension("dynamic"),
        )
        .env("RUSTFLAGS", "-C prefer-dynamic")
        .output()
        .expect("runner starts");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let xml = std::fs::read_to_string(&output).expect("result written");
    assert!(case(&xml, "ordinary").contains("name=\"ordinary\""));
}

#[trace("FR-006-AC-22")]
#[test]
fn the_executed_binary_is_the_inspected_one_under_feature_unification() {
    let bins = common::build("unified", &["--workspace"]);
    let out = tempfile::tempdir().expect("temp dir");
    let result = out.path().join("result.xml");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_ix-trace-run"))
        .arg("--output")
        .arg(&result)
        .arg("--manifest-path")
        .arg(common::manifest("unified"))
        .arg("--workspace")
        .env("CARGO_TARGET_DIR", common::target_dir())
        .env("IXTRACE_EXE_OUT", out.path())
        .status()
        .expect("runner starts");
    assert!(status.success());
    for name in ["a", "b"] {
        let ran = std::fs::read_to_string(out.path().join(name)).expect("test recorded its path");
        let inspected = &common::binary(&bins, name).executable;
        assert_eq!(std::path::Path::new(&ran), inspected, "package {name}");
    }
}

#[trace("FR-006-AC-23")]
#[test]
fn a_configured_target_runner_is_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    let result = dir.path().join("result.xml");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ix-trace-run"))
        .arg("--output")
        .arg(&result)
        .arg("--manifest-path")
        .arg(common::manifest("harness_false"))
        .env("CARGO_TARGET_DIR", common::target_dir())
        .env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER", "true")
        .output()
        .expect("runner starts");
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not support target runners"));
    assert!(!result.exists(), "a refused run must write no result file");
}

#[trace("FR-006-AC-24", "FR-006-AC-19")]
#[test]
fn nested_and_free_tests_with_identical_record_fields_remain_ambiguous() {
    let run = runner(
        "nested_collision",
        &["--features", "emit"],
        &["--test-threads=4"],
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(run.stderr.contains("ambiguous"), "{}", run.stderr);
    assert!(
        run.stderr.contains("libtest name `check`"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("libtest name `other`"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("TC-903") && run.stderr.contains("TC-904"),
        "{}",
        run.stderr
    );
    assert!(
        !case(&run.xml, "collision").contains("<property"),
        "{}",
        run.xml
    );
}

#[trace("TC-023", "FR-006-AC-25")]
#[test]
fn tc023_a_path_included_module_keeps_its_marks() {
    let run = runner("path_mod", &["--features", "emit"], &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(
        !run.stderr.contains("belongs to no listed test"),
        "{}",
        run.stderr
    );
    for (name, file, id) in [
        ("off_tree", "other/outside.rs", "TC-500"),
        ("nested::deeper", "other/outside.rs", "TC-501"),
        ("from_an_included_file", "other/child.rs", "TC-502"),
        ("inside_inline", "extra/inner.rs", "TC-503"),
        ("under_cfg_attr", "other/switched.rs", "TC-504"),
        ("a_regression", "tests/regression/numbers.rs", "TC-505"),
    ] {
        let c = case(&run.xml, name);
        assert!(c.contains(&format!("value=\"{id}\"")), "{c}");
        assert!(c.contains(&format!("file=\"{file}\"")), "{c}");
    }
}
