use crate::helpers::{ExpectedError, InvalidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_link_with_target_blank() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "link-with-target-blank",
        &[],
        &[InvalidCase::ts(
            r#"window.open('https://example.com/dangerous1'); // Noncompliant {{Make sure not using "noopener" is safe here.}}
    // ^^^^
window.open('http://example.com/dangerous2'); // Noncompliant {{Make sure not using "noopener" is safe here.}}

window.open('https://example.com/dangerous3', 'windowname', 'resizable'); // Noncompliant {{Make sure not using "noopener" is safe here.}}

window.open('https://example.com/dangerous4', 'windowname', 123); // Noncompliant {{Make sure not using "noopener" is safe here.}}

window.open('test.html');

window.open(123);

window.open('https://example.com/dangerous5', 'windowname', 'noopener');

window.open('https://example.com/dangerous6', 'windowname', 'resizable,scrollbars,status,noopener');

window.open('http-protocol-explained.pdf');

function open() {
  console.log('hello');
}
open('https://example.com/dangerous7', 'windowname', 'resizable');

window.notOpen('https://example.com/dangerous8', 'windowname', 'resizable');

const httpUrl = 'https://example.com/dangerous9';
const otherUrl = 'file://whatever';
const requiredOption = 'noopener';
const missingRequiredOption = 'resizable';
const nullVar = null;

window.open(httpUrl, 'windowname', missingRequiredOption); // Noncompliant {{Make sure not using "noopener" is safe here.}}

window.open(otherUrl, 'windowname', missingRequiredOption);

window.open(httpUrl, 'windowname', requiredOption);

window.open(nullVar, 'windowname', nullVar);

this.window.open('https://example.com/dangerous10', 'windowname', 'resizable'); // Noncompliant {{Make sure not using "noopener" is safe here.}}

window.open();
"#,
            vec![
                ExpectedError::at("missingNoopener", 1, 8)
                    .with_description(r#"Make sure not using "noopener" is safe here."#),
                ExpectedError::line("missingNoopener", 3),
                ExpectedError::line("missingNoopener", 5),
                ExpectedError::line("missingNoopener", 7),
                ExpectedError::line("missingNoopener", 32),
                ExpectedError::line("missingNoopener", 40),
            ],
        )],
    );
}
