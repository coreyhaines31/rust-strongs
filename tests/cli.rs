//! The `strongs` command against the bundled data: output shapes, edge cases and exit codes.

use std::path::Path;
use std::process::Command;

use strongs::cli::{run, EXIT_DATA, EXIT_NOT_FOUND, EXIT_OK, EXIT_USAGE, USAGE};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data");

/// Runs the command with captured output against the bundled data, as if run from the
/// repository root with no `$STRONGS_DATA`. Returns the exit status, stdout and stderr.
fn check_run(args: &[&str]) -> (u8, String, String) {
    let mut full: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    if !args.contains(&"--data") {
        full.extend(["--data".into(), DATA.into()]);
    }
    run_with(&full, None)
}

fn run_with(args: &[String], strongs_data: Option<&str>) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = run(args, strongs_data, &mut out, &mut err);
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn strongs_h430_prints_the_entry() {
    let (status, out, err) = check_run(&["H430"]);
    assert_eq!(status, EXIT_OK);
    assert_eq!(err, "");
    assert!(out.starts_with(
        "H430  'elohiym\n  pronunciation: el-o-heem'\n  derivation:    plural of 433;\n"
    ));
    assert!(out.contains("\n  KJV usage:     angels, X exceeding,"));
    assert!(out.ends_with("\n  see also:      H433\n"));
}

#[test]
fn strongs_g26_json_prints_one_json_object() {
    let (status, out, _) = check_run(&["G26", "--json"]);
    assert_eq!(status, EXIT_OK);
    assert_eq!(
        out,
        concat!(
            r#"{"query":"G26","found":true,"number":"G26","padded":"G0026","language":"greek","#,
            r#""lemma":"ἀγάπη","transliteration":"agápē","pronunciation":"ag-ah'-pay","variants":null,"#,
            r#""derivation":"from G25;","definition":"love, i.e. affection or benevolence; specially (plural) a love-feast","#,
            r#""usage":"(feast of) charity(-ably), dear, love.","refs":["G25"]}"#,
            "\n"
        )
    );
}

#[test]
fn hebrew_json_has_a_null_lemma_and_escapes_quotes() {
    let (status, out, _) = check_run(&["--json", "--hebrew", "0430"]);
    assert_eq!(status, EXIT_OK);
    assert!(out.starts_with(r#"{"query":"0430","found":true,"number":"H430","padded":"H0430","language":"hebrew","lemma":null,"#));
    let (_, h1, _) = check_run(&["H1", "--json"]);
    assert!(h1.contains(r#"Compare names in \"Abi-\".","refs":[]}"#));
}

#[test]
fn bare_numbers_need_hebrew_or_greek() {
    let (status, out, err) = check_run(&["430"]);
    assert_eq!(status, EXIT_USAGE);
    assert_eq!(out, "");
    assert!(err.contains("\"430\" has no H or G prefix"));
    let (s2, o2, _) = check_run(&["430", "--greek"]);
    assert_eq!(s2, EXIT_OK);
    assert!(o2.starts_with("G430  "));
}

#[test]
fn unknown_and_unused_numbers_exit_1() {
    let (status, _, err) = check_run(&["H9999"]);
    assert_eq!(status, EXIT_NOT_FOUND);
    assert_eq!(
        err,
        "strongs: H9999 is not in Strong's dictionary (H1 to H8674)\n"
    );
    let (s2, _, e2) = check_run(&["G3203"]);
    assert_eq!(s2, EXIT_NOT_FOUND);
    assert!(e2.contains("G3203 is a number Strong left unused"));
    let (s3, o3, _) = check_run(&["G5625", "--json"]);
    assert_eq!(s3, EXIT_NOT_FOUND);
    assert_eq!(
        o3,
        "{\"query\":\"G5625\",\"found\":false,\"number\":\"G5625\",\"language\":\"greek\",\"error\":\"not_found\",\"message\":\"G5625 is not in Strong's dictionary (G1 to G5624)\"}\n"
    );
    let (_, o4, _) = check_run(&["g02717", "--json"]);
    assert!(o4.contains("\"query\":\"g02717\",\"found\":false,\"number\":\"G2717\",\"language\":\"greek\",\"error\":\"unused\","));
}

#[test]
fn invalid_input_exits_2_even_next_to_good_numbers() {
    let (status, out, err) = check_run(&["G26", "X1", "H9999"]);
    assert_eq!(status, EXIT_USAGE);
    assert!(out.starts_with("G26  "));
    assert!(err.contains("\"X1\" is not a Strong's number"));
    assert!(err.contains("H9999 is not in Strong's dictionary"));
    let (s2, o2, e2) = check_run(&["--json", "H0"]);
    assert_eq!(s2, EXIT_USAGE);
    assert_eq!(e2, "");
    assert_eq!(
        o2,
        "{\"query\":\"H0\",\"found\":false,\"error\":\"invalid_number\",\"message\":\"\\\"H0\\\" is zero; Strong's numbers start at 1\"}\n"
    );
}

#[test]
fn several_numbers_print_in_order() {
    let (status, out, _) = check_run(&["H1", "G3056", "--json"]);
    assert_eq!(status, EXIT_OK);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("{\"query\":\"H1\","));
    assert!(lines[1].starts_with("{\"query\":\"G3056\","));
    let (_, text, _) = check_run(&["H2", "H1"]);
    assert!(text.starts_with("H2  'ab\n"));
    assert!(text.contains("\n\nH1  'ab\n"));
}

#[test]
fn search_lists_matching_entries_one_per_line() {
    let (status, out, _) = check_run(&["search", "agape"]);
    assert_eq!(status, EXIT_OK);
    assert_eq!(
        out,
        "G26\tἀγάπη agápē\tlove, i.e. affection or benevolence; specially (plural) a love-feast\nG27\tἀγαπητός agapētós\tbeloved\n"
    );
    let (s2, o2, _) = check_run(&["search", "--hebrew", "--limit", "1", "ab"]);
    assert_eq!(s2, EXIT_OK);
    assert_eq!(o2.lines().count(), 1);
    assert!(o2.starts_with("H1\t'ab\t"));
    let (s3, _, e3) = check_run(&["search", "qqqq"]);
    assert_eq!(s3, EXIT_NOT_FOUND);
    assert!(e3.contains("no entry starts with \"qqqq\""));
    let (s4, o4, _) = check_run(&["search", "qqqq", "--json"]);
    assert_eq!(s4, EXIT_NOT_FOUND);
    assert_eq!(o4, "{\"query\":\"qqqq\",\"found\":false,\"error\":\"not_found\",\"message\":\"no entry starts with \\\"qqqq\\\"\"}\n");
    let (_, o5, _) = check_run(&["search", "search"]);
    assert!(o5.is_empty());
}

#[test]
fn search_json_uses_the_prefix_as_the_query() {
    let (status, out, _) = check_run(&["search", "ΛΌΓΟΣ", "--json"]);
    assert_eq!(status, EXIT_OK);
    assert!(out.starts_with("{\"query\":\"ΛΌΓΟΣ\",\"found\":true,\"number\":\"G3056\","));
    assert_eq!(out.lines().count(), 1);
}

#[test]
fn search_limits_to_20_by_default() {
    let (status, out, _) = check_run(&["search", "a"]);
    assert_eq!(status, EXIT_OK);
    assert_eq!(out.lines().count(), 20);
}

#[test]
fn help_prints_usage_and_exits_0() {
    let (status, out, _) = check_run(&["--help"]);
    assert_eq!(status, EXIT_OK);
    assert_eq!(out, USAGE);
    assert!(out.starts_with("usage: strongs [options] NUMBER...\n"));
    assert!(out.contains("(default: $STRONGS_DATA, else ./data)"));
    let (s2, _, _) = check_run(&["-h", "X1", "--greek"]);
    assert_eq!(s2, EXIT_OK);
}

#[test]
fn bad_usage_exits_2() {
    let cases: &[&[&str]] = &[
        &[],
        &["--frobnicate"],
        &["--data"],
        &["--limit", "0", "search", "a"],
        &["--limit", "-3", "search", "a"],
        &["--limit", "x", "search", "a"],
        &["--hebrew", "--greek", "1"],
        &["search"],
        &["search", "a", "b"],
    ];
    for args in cases {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let (status, out, err) = run_with(&args, Some(DATA));
        assert_eq!(status, EXIT_USAGE, "{args:?}");
        assert_eq!(out, "", "{args:?}");
        assert!(err.contains("Try 'strongs --help'."), "{args:?}");
    }
}

#[test]
fn a_missing_data_directory_exits_3() {
    let (status, _, err) = check_run(&["--data", "no/such/dir", "H1"]);
    assert_eq!(status, EXIT_DATA);
    assert_eq!(
        err,
        "strongs: no Strong's data in \"no/such/dir\": cannot read no/such/dir/hebrew.tsv\nPass --data DIR or set STRONGS_DATA to the directory holding hebrew.tsv and greek.tsv.\n"
    );
}

#[test]
fn data_comes_from_the_flag_then_strongs_data_then_dot_data() {
    let args = |a: &[&str]| -> Vec<String> { a.iter().map(|s| s.to_string()).collect() };
    let (status, _, _) = run_with(&args(&["H1"]), Some(DATA));
    assert_eq!(status, EXIT_OK);
    let (s2, _, _) = run_with(&args(&["H1", "--data", DATA]), Some("no/such/dir"));
    assert_eq!(s2, EXIT_OK);
    let (s3, _, e3) = run_with(&args(&["H1"]), Some("no/such/dir"));
    assert_eq!(s3, EXIT_DATA);
    assert!(e3.contains("no Strong's data in \"no/such/dir\""));
    // Tests run from the package root, so ./data is the bundled data. An empty
    // STRONGS_DATA counts as unset.
    for env in [None, Some("")] {
        let (s4, o4, _) = run_with(&args(&["H1"]), env);
        assert_eq!(s4, EXIT_OK);
        assert!(o4.starts_with("H1  'ab\n"));
    }
}

#[test]
fn malformed_data_exits_3_with_the_line_at_fault() {
    let dir = std::env::temp_dir().join(format!("strongs-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(Path::new(DATA).join("greek.tsv"), dir.join("greek.tsv")).unwrap();
    std::fs::write(
        dir.join("hebrew.tsv"),
        format!("{}\nH2\t\t\t\t\t\t\t\t\n", strongs::HEADER),
    )
    .unwrap();
    let d = dir.to_str().unwrap();
    let (status, _, err) = check_run(&["--data", d, "H1"]);
    assert_eq!(status, EXIT_DATA);
    assert!(err.contains("\": hebrew.tsv:2: expected H1, found H2\n"));
    std::fs::write(dir.join("hebrew.tsv"), b"\xff\xfe").unwrap();
    let (s2, _, e2) = check_run(&["--data", d, "H1"]);
    assert_eq!(s2, EXIT_DATA);
    assert!(e2.contains("\": a data file is not valid UTF-8\n"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_binary_exits_with_the_status_run_returns() {
    let status = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_strongs"))
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env_remove("STRONGS_DATA")
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(status(&["H1", "g0026", "H8674", "G5624"]), Some(0));
    assert_eq!(status(&["H9999"]), Some(1));
    assert_eq!(status(&["X1"]), Some(2));
    assert_eq!(status(&["--data", "/nonexistent", "H1"]), Some(3));
}
