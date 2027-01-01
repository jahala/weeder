//! The syntax mask, reading TypeScript and JavaScript (#227, #229).
//!
//! A regular expression is a literal with delimiters of its own, and it may
//! hold any character that opens something in code: a backtick, a quote, the
//! two marks a comment starts with. Read as code, a backtick in one opened a
//! template that swallowed the rest of the file, and every rule went blind
//! there. The same slash also divides, so the scan asks what stands in front of
//! it. A template's `${…}` is code with literals of its own, so a backtick in
//! one of those does not close the template around it.

use weeder::core::syntax::Mask;
use weeder::core::Lang;

fn mask(source: &str) -> Mask {
    Mask::of(Lang::TypeScript, source)
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Whether the line after `first` is still read as the code it is.
fn goes_on(first: &str) -> bool {
    mask(&format!("{first}\nafter(1);\n"))
        .code(first.lines().count() as u32 + 1)
        .contains("after(1);")
}

#[test]
fn what_a_regular_expression_holds_opens_nothing() {
    for line in [
        "const tick = /`/;",
        "expect(page()).toMatch(/a `?b/);",
        "const parts = text.split(/[`/]/);",
        "const open = /[/*]/;",
        "const escaped = /\\/`/gi;",
        "return /`/.test(text);",
        "const named = (text) => /`/.test(text);",
        "const either = found || /`/.test(text);",
        "if (!/`/.test(text)) stop();",
        "case /`/.test(text):",
    ] {
        assert!(goes_on(line), "`{line}` leaves nothing open");
    }
    // At the start of a line, where what stands in front of it is above.
    assert!(goes_on("const tick =\n  /`/;"));
}

#[test]
fn a_regular_expression_is_a_literal_and_the_line_goes_on_behind_it() {
    let read = mask("const a = /it's \"/g; it.skip(\"b\"); // why\n");
    assert_eq!(squeezed(&read.code(1)), "const a = g; it.skip( );");
    assert_eq!(squeezed(&read.literals(1)), "/it's \"/ \"b\"");
    assert_eq!(read.comments(1).trim(), "// why");
}

#[test]
fn a_slash_that_divides_opens_no_regular_expression() {
    // Each line divides twice, so a reader that took the first slash for an
    // opener would hide what stands between the two.
    for line in [
        "const a = total / it.skip / 2;",
        "const a = (b + c) / it.skip / 2;",
        "const a = rows[0] / it.skip / 2;",
        "const a = count++ / it.skip / 2;",
        "const a = width! / it.skip / 2;",
        "const a = 10 / it.skip / 2;",
        "const a = \"10\" / it.skip / 2;",
        "const a = total /* px */ / it.skip / 2;",
        "const a = this.return / it.skip / 2;",
        "const a = <b>x</b>; it.skip(<i>y</i>);",
    ] {
        assert!(
            mask(line).code(1).contains("it.skip"),
            "`{line}` holds no regular expression: {}",
            mask(line).code(1)
        );
    }
    let broken = mask("const a = total\n  / it.skip / 2;\n");
    assert!(broken.code(2).contains("it.skip"));
}

#[test]
fn a_slash_nothing_closes_hides_nothing() {
    let read = mask("const a = [ / it.skip(1);\nit.only(2);\n");
    assert!(read.code(1).contains("it.skip(1);"));
    assert!(read.code(2).contains("it.only(2);"));
}

#[test]
fn a_template_ends_at_its_own_backtick_and_not_at_one_inside_its_code() {
    for line in [
        "const a = `x ${text.replace(/`/g, \"\")} y`;",
        "const a = `x ${text.split(\"`\").length} y`;",
        "const a = `x ${rows.map((r) => { return `<${r}>`; })} y`;",
        "const a = `x ${ {a: 1}.a } y`;",
        "const a = `x \\${ y`;",
        "const a = `x $ { y`;",
    ] {
        assert!(goes_on(line), "`{line}` closes what it opens");
        assert_eq!(
            squeezed(&mask(line).code(1)),
            "const a = ;",
            "`{line}` is one template, its code included"
        );
    }
    assert!(goes_on(
        "const a = `x ${\n  text.replace(/`/g, \"\")\n} y`;"
    ));
}

#[test]
fn a_line_of_slashes_is_read_in_one_pass() {
    // A class nothing closes, over and over: a reader that looked for the end
    // of each from the start would take minutes over this line.
    let hostile = "=/[".repeat(300_000);
    let begun = std::time::Instant::now();
    assert_eq!(mask(&hostile).line_count(), 1);
    assert!(
        begun.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        begun.elapsed()
    );
}
