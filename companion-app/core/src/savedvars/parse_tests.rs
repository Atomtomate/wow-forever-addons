//! Tests of the parser that the Go package had as unit tests; the byte-for-byte comparison with
//! the Go output is `tests/golden_coreb.rs`.

use super::parse::{Value, parse};

const SAMPLE: &[u8] = include_bytes!("../../tests/golden-coreb/savedvars/parse/001-sample.lua");

fn top_value(src: &str, name: &str) -> Value {
    parse(src.as_bytes()).unwrap().remove(name).unwrap()
}

fn texts(v: &Value) -> Vec<Vec<u8>> {
    let Value::Table(t) = v else { panic!("not a table") };
    t.list()
        .into_iter()
        .map(|v| {
            if let Value::Str(s) = v {
                s.clone()
            } else {
                panic!("not a string")
            }
        })
        .collect()
}

#[test]
fn escapes() {
    let v = top_value("X = { \"a\\\"b\\\\c\\n\\065\\0661\\a\" }\n", "X");
    assert_eq!(texts(&v), vec![b"a\"b\\c\nAB1\x07".to_vec()]);
}

/// Forms the client does not write are refused, so a file anyone on the PC can edit has a small
/// surface.
#[test]
fn forms_the_client_does_not_write_are_errors() {
    for s in [
        "X = [[long]]",
        "X = [==[long]==]",
        "X = 0x1F",
        "X = 'single'",
        "--[[ long\ncomment ]]\nX = 1",
    ] {
        assert!(parse(s.as_bytes()).is_err(), "{s:?} parsed");
    }
}

#[test]
fn long_comment_opener_is_a_line_comment() {
    let top = parse(b"X = 1 --[[ not long\nY = 2").unwrap();
    assert_eq!(top["Y"], Value::Num(2.0));
}

#[test]
fn malformed_input_is_an_error_not_a_panic() {
    let deep = format!("X = {}", "{".repeat(45));
    for s in [
        "",
        "X",
        "X =",
        "X = {",
        "X = { a =",
        "X = \"abc",
        "X = { [1 = 2 }",
        "X = 1e",
        &deep,
        "X = \\",
        "X = \"\\999\"",
        "= 5",
        "X = foo",
        "-- [[ never closed",
    ] {
        let _ = parse(s.as_bytes());
    }
    assert!(parse(deep.as_bytes()).is_err());
}

#[test]
fn every_prefix_of_the_sample_is_an_error_or_whole() {
    let text = std::str::from_utf8(SAMPLE).unwrap();
    let cut = text[..text.find("OtherVar").unwrap()].rfind('}').unwrap();
    for i in 1..cut {
        if text[..i].trim().is_empty() {
            continue;
        }
        assert!(parse(&SAMPLE[..i]).is_err(), "a file cut at {i} parsed");
    }
}

/// The Go fuzz target, made deterministic: seeded mutations of the sample must never panic.
#[test]
fn mutated_inputs_never_panic() {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..10_000 {
        let mut b = SAMPLE.to_vec();
        for _ in 0..(next() % 4 + 1) {
            if b.is_empty() {
                break;
            }
            let at = (next() % b.len() as u64) as usize;
            match next() % 4 {
                0 => b[at] = next() as u8,
                1 => {
                    b.remove(at);
                }
                2 => b.insert(at, b"{}\"\\-=[],;.e0"[(next() % 13) as usize]),
                _ => b.truncate(at.max(1)),
            }
        }
        let _ = parse(&b);
    }
}

#[test]
fn crlf_reads_like_lf() {
    let lf = String::from_utf8(SAMPLE.to_vec()).unwrap().replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(parse(lf.as_bytes()).unwrap(), parse(crlf.as_bytes()).unwrap());
    for s in [
        "X = 1 -- comment\r\n",
        "X = { 1, -- [1]\r\n 2 } -- end",
        "X = \"a\\\r\nb\"\r\n",
    ] {
        assert!(parse(s.as_bytes()).is_ok(), "{s:?}");
    }
    assert_eq!(top_value("X = \"a\\\r\nb\"\r\n", "X"), Value::Str(b"a\nb".to_vec()));
}

#[test]
fn numbers_follow_go_where_rust_differs() {
    assert!(parse(b"X = 1e999").is_err());
    assert_eq!(top_value("X = 1e-400", "X"), Value::Num(0.0));
    assert_eq!(top_value("X = 1.", "X"), Value::Num(1.0));
    for bad in ["X = -", "X = .", "X = 1e"] {
        assert!(parse(bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn table_get_is_first_match_and_list_stops_at_a_gap() {
    let Value::Table(t) = top_value("X = { a = 1, a = 2, 10, 20, [4] = 40, [3] = 30 }", "X") else {
        panic!()
    };
    assert_eq!(t.get("a"), &Value::Num(1.0));
    assert_eq!(t.get("zz"), &Value::Nil);
    assert_eq!(
        t.list(),
        vec![
            &Value::Num(10.0),
            &Value::Num(20.0),
            &Value::Num(30.0),
            &Value::Num(40.0)
        ]
    );
    let Value::Table(t) = top_value("X = { 1, [3] = 3 }", "X") else {
        panic!()
    };
    assert_eq!(t.list().len(), 1);
}
