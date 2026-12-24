use super::*;

fn parse(text: &str) -> Document {
    Document::parse(text.to_owned()).unwrap()
}

fn error_of(text: &str) -> ParseError {
    Document::parse(text.to_owned()).err().unwrap()
}

fn assert_value(text: &str, expected: &str) {
    let document = parse(text);
    assert_eq!(document.entries().len(), 1, "{text:?}");
    assert_eq!(document.entries()[0].name, "A", "{text:?}");
    assert_eq!(document.entries()[0].value, expected, "{text:?}");
}

#[test]
fn reads_unquoted_values() {
    assert_value("A=plain", "plain");
    assert_value("A = spaced out \t", "spaced out");
    assert_value("A=", "");
    assert_value("A=x=y", "x=y");
    assert_value("A=it's", "it's");
    assert_value(r#"A={"key":1}"#, r#"{"key":1}"#);
    assert_value(r"A=C:\new", r"C:\new");
    assert_value("A=windows\r\n", "windows");
    assert_value("\u{feff}A=marked", "marked");
}

#[test]
fn reads_export_prefix() {
    assert_value("export A=1", "1");
    assert_value("  export\t A='1'", "1");
    assert_eq!(parse("exported=1").entries()[0].name, "exported");
    assert_eq!(parse("export=1").entries()[0].name, "export");
}

#[test]
fn separates_comments_from_values() {
    assert_value("# first\n\n  # second\nA=1 # third", "1");
    assert_value("A=#fff", "#fff");
    assert_value("A=/a#b", "/a#b");
    assert_value("A= # nothing", "");
    assert_value("A='x # y' # z", "x # y");
}

#[test]
fn single_quotes_are_literal() {
    assert_value(r"A='a\n$B'", r"a\n$B");
    assert_value("A='one\ntwo'", "one\ntwo");
}

#[test]
fn double_quotes_understand_escapes() {
    assert_value(r#"A="a\nb\tc\rd""#, "a\nb\tc\rd");
    assert_value(r#"A="\"\\\$\`""#, "\"\\$`");
    assert_value(r#"A="\d $HOME""#, r"\d $HOME");
    assert_value("A=\"one\ntwo\"", "one\ntwo");
}

#[test]
fn malformed_lines_report_their_number() {
    let cases = [
        ("A=1\nnonsense", 2, Problem::MissingEquals),
        ("export A", 1, Problem::MissingEquals),
        ("\n=1", 2, Problem::InvalidName),
        ("1A=1", 1, Problem::InvalidName),
        ("A-B=1", 1, Problem::InvalidName),
        ("É=1", 1, Problem::InvalidName),
        ("A='x\ny'\nB=\"open\n\n", 3, Problem::UnterminatedQuote),
        ("A='open", 1, Problem::UnterminatedQuote),
        ("A=\"open\\", 1, Problem::UnterminatedQuote),
        ("A='x'y", 1, Problem::TextAfterQuote),
        ("A=\"x\"#y", 1, Problem::TextAfterQuote),
        ("A='1\n2'\nB=1\nA=2", 4, Problem::DuplicateName { first_line: 1 }),
        ("A=a\0b", 1, Problem::NulByte),
    ];
    for (text, line, problem) in cases {
        assert_eq!(error_of(text), ParseError { line, problem }, "{text:?}");
    }
}

#[test]
fn invalid_utf8_reports_its_line() {
    let error = Document::parse_bytes(b"A=1\nB=\xff".to_vec()).err().unwrap();
    assert_eq!(error, ParseError { line: 2, problem: Problem::InvalidUtf8 });
}

#[test]
fn editing_changes_only_the_value() {
    let document = parse("# top\r\nexport A = old # why\r\nB=\"x\ny\" # keep\nC= # empty");
    let edited = document.with_value("A", "new").unwrap();
    let edited = edited.with_value("B", "z").unwrap().with_value("C", "c").unwrap();
    assert_eq!(edited.text(), "# top\r\nexport A = 'new' # why\r\nB='z' # keep\nC='c' # empty");
}

#[test]
fn editing_appends_unknown_names() {
    assert_eq!(parse("A=1").with_value("B", "2").unwrap().text(), "A=1\nB='2'\n");
    assert_eq!(parse("").with_value("B", "").unwrap().text(), "B=''\n");
}

#[test]
fn edited_values_survive_a_round_trip() {
    let values = ["", " padded ", "it's", "'\"\\$`", "#x # y", "a\nb\r\nc", r"'\n\t\\", "ğüş' 🔑", "'"];
    for value in values {
        let edited = parse("A=old\nB=1").with_value("A", value).unwrap();
        assert_eq!(edited.entries()[0].value, value);
        assert_eq!(edited.entries()[1].value, "1");
    }
}

#[test]
fn editing_rejects_nul() {
    let error = parse("A=1").with_value("A", "x\0").err().unwrap();
    assert_eq!(error.problem, Problem::NulByte);
}

#[test]
fn removing_takes_the_whole_assignment_and_nothing_else() {
    let document = parse("\u{feff}# top\n  export A=1 # why\r\n\n# b\nB=\"x\ny\" # z\nC=3");
    let without = |name: &str| document.without(document.entry(name).unwrap()).unwrap().text().to_owned();
    assert_eq!(without("A"), "\u{feff}# top\n\n# b\nB=\"x\ny\" # z\nC=3");
    assert_eq!(without("B"), "\u{feff}# top\n  export A=1 # why\r\n\n# b\nC=3");
    assert_eq!(without("C"), "\u{feff}# top\n  export A=1 # why\r\n\n# b\nB=\"x\ny\" # z\n");
}

#[test]
fn renaming_changes_only_the_name() {
    let document = parse("# A\n export  A = A # A\nexport=2\n");
    let renamed = document.renamed(document.entry("A").unwrap(), "LONGER").unwrap();
    assert_eq!(renamed.text(), "# A\n export  LONGER = A # A\nexport=2\n");
    let renamed = renamed.renamed(renamed.entry("export").unwrap(), "B").unwrap();
    assert_eq!(renamed.text(), "# A\n export  LONGER = A # A\nB=2\n");
}

#[test]
fn merging_updates_in_place_and_appends_the_rest() {
    let document = parse("# top\nA=1 # a\nB=2\nC=3");
    let (merged, names) = document.merged(&parse("# ignored\nNEW=n\nC=long value\nB=2\nA=x\n")).unwrap();
    assert_eq!(merged.text(), "# top\nA='x' # a\nB=2\nC='long value'\nNEW='n'\n");
    assert_eq!(names, MergedNames { added: vec!["NEW".into()], changed: vec!["C".into(), "A".into()] });
}
