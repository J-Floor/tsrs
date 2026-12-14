use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;
use tsrs_lint::sonar_rules::links_identical_texts_different_targets::normalize_destination;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const CB_FIXTURE_TSX: &str = r#"// Same accessible name, different destination: Noncompliant, with secondary location.
  <a href="/docs/react">Documentation</a>;
//^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/docs/vue">Documentation</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 2.}}

// Accessible name is normalized (trim, collapse whitespace, case-fold) before comparison.
  <a href="/pricing/enterprise"> Enterprise   Plan </a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/pricing/starter">enterprise plan</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 7.}}

// http and https are treated as an equivalent scheme: compliant.
  <a href="http://example.com/about">About us</a>;
  <a href="https://example.com/about">About us</a>;

// A different host is a different destination, even with the same scheme and path: Noncompliant.
  <a href="https://example.com/contact">Contact us</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="https://other.com/contact">Contact us</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 16.}}

// A protocol-relative href keeps its host too, rather than collapsing onto the local path: Noncompliant.
  <a href="//cdn.example.com/widget">Widget docs</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/widget">Widget docs</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 21.}}

// Leading whitespace is stripped before parsing, as browsers do, so the host is still kept: Noncompliant.
  <a href="  //cdn.example.com/script">Script docs</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/script">Script docs</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 26.}}

// A same-scheme href without slashes (`https:path`) is relative per WHATWG, so it targets the local path: compliant.
  <a href="https:pricing">Pricing</a>;
  <a href="/pricing">Pricing</a>;

// Different query string is a different destination: Noncompliant.
  <a href="/search?q=cats">Search</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/search?q=dogs">Search</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 35.}}

// Query parameter order is significant: reordered parameters count as a different destination: Noncompliant.
  <a href="/filter?color=red&size=m">Filter</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/filter?size=m&color=red">Filter</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 40.}}

// A bare in-page fragment is discarded before comparing: compliant.
  <a href="/article#intro">Read more</a>;
  <a href="/article#conclusion">Read more</a>;

// A routing-style fragment (leading #/ or #!) is kept as significant: Noncompliant.
  <a href="/app#/profile">Account</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/app#/settings">Account</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 49.}}

// A dynamic href cannot be resolved statically: the anchor is excluded, never flagged.
  <a href={url}>Dashboard</a>;
  <a href="/dashboard">Dashboard</a>;

// aria-label establishes the accessible name, even when the visible text differs.
  <a href="/help/en" aria-label="Get help">FAQ</a>;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/help/fr" aria-label="Get help">Support</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 58.}}

// Compliant: same visible text, but distinct aria-labels give each link a different accessible
// name, so the identical "Read more" text alone never causes them to be compared.
const distinctAriaLabelsSameParent = (
  <div>
    <a href="/posts/1" aria-label="Read more about the first post">Read more</a>
    <a href="/posts/2" aria-label="Read more about the second post">Read more</a>
  </div>
);

// A numeric expression child renders as visible text and makes the names differ: compliant.
  <a href="/items/1">Item {1}</a>;
  <a href="/items/2">Item {2}</a>;

// The numeric contribution is compared, not dropped: same number, different target is Noncompliant.
  <a href="/items/3">Item {3}</a>;
//^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/items/4">Item {3}</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 76.}}

// No accessible name at all: excluded from this rule (see S6827).
  <a href="/settings"><Icon /></a>;
  <a href="/profile"><Icon /></a>;

// The alt text of a nested image contributes to the accessible name.
  <a href="/team/alice"><img src="alice.png" alt="Team member" /></a>;
//^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/team/bob"><img src="bob.png" alt="Team member" /></a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 85.}}

// Content hidden from screen readers is skipped when computing the accessible name.
  <a href="/cart"><span aria-hidden="true">→</span> View cart</a>;
//^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/checkout"><span aria-hidden="true">→</span> View cart</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 90.}}

// title is used as a last resort accessible name, when there is no text content.
  <a href="/download/en" title="Download the file" />;
//^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/download/fr" title="Download the file" />; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 95.}}

// Only native/JSX "a" elements are considered; role="link" is out of scope for v1.
  <span role="link" onClick={goHome}>Home</span>;
  <span role="link" onClick={goWork}>Home</span>;

// An unresolved spread attribute could set href, aria-label or title: excluded conservatively.
  <a {...linkProps} href="/one">Learn more</a>;
  <a href="/two">Learn more</a>;

// A resolvable spread that could set a visibility prop (hidden/aria-hidden/style) is also treated
// as unresolvable: excluded conservatively, so it is never wrongly compared as a visible link.
  <a {...{ hidden: true }} href="/hidden-spread/1">Spread hidden</a>;
  <a href="/hidden-spread/2">Spread hidden</a>;

// Each mismatch is reported against the closest preceding link, not the original first occurrence.
  <a href="/plans/basic">View plans</a>;
//^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/plans/pro">View plans</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 113.}}
//^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/plans/basic">View plans</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 115.}}
//^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/plans/enterprise">View plans</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 117.}}

// ---------------------------------------------------------------------------------------------
// Parent-scoping: only anchors sharing the same immediate JSX parent are compared.
// ---------------------------------------------------------------------------------------------

// Compliant: links under different parent containers are never compared, even with identical
// text - the surrounding context (a distinct <article>) disambiguates each link (WCAG 2.4.4).
const differentParents = (
  <>
    <article>
      <a href="/posts/1">Read more</a>
    </article>
    <article>
      <a href="/posts/2">Read more</a>
    </article>
  </>
);

// Compliant: nested-but-distinct parents are still different parents.
const nestedDistinctParents = (
  <>
    <div><span><a href="/contact/x">Contact</a></span></div>
    <div><span><a href="/contact/y">Contact</a></span></div>
  </>
);

// Reports an issue: same immediate parent, same text, different targets. Wrapped in an array so
// the trailing comment sits in expression position rather than raw JSX-children text.
const sameParent = (
  <div>
    {[
      <a href="/user/1/edit">Edit</a>,
    //^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      <a href="/user/2/edit">Edit</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 151.}}
    ]}
  </div>
);

// Compliant: same parent, same text, same target.
const sameParentSameTarget = (
  <div>
    <a href="/help">Help</a>
    <a href="/help">Help</a>
  </div>
);

// ---------------------------------------------------------------------------------------------
// Hidden links are excluded from comparison entirely.
// ---------------------------------------------------------------------------------------------

// Compliant: a link hidden via aria-hidden is excluded from comparison.
const hiddenAriaHidden = (
  <div>
    <a href="/hidden/1" aria-hidden="true">Hidden</a>
    <a href="/hidden/2">Hidden</a>
  </div>
);

// Compliant: a link hidden via the boolean `hidden` attribute is excluded from comparison.
const hiddenAttribute = (
  <div>
    <a href="/hattr/1" hidden>Hattr</a>
    <a href="/hattr/2">Hattr</a>
  </div>
);

// Compliant: a link hidden via an object-form inline style is excluded from comparison.
const hiddenDisplayNoneObject = (
  <div>
    <a href="/style/1" style={{ display: 'none' }}>Styled</a>
    <a href="/style/2">Styled</a>
  </div>
);

// String styles are invalid in React, so a raw style string does not hide the link: Noncompliant.
// Kept as an example in case JSX frameworks that accept string styles are supported.
const hiddenDisplayNoneString = (
  <div>
    {[
      <a href="/rawstyle/1" style="display:none">Rawstyled</a>,
    //^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      <a href="/rawstyle/2">Rawstyled</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 199.}}
    ]}
  </div>
);

// ---------------------------------------------------------------------------------------------
// Mutually exclusive conditional branches are never compared against each other.
// ---------------------------------------------------------------------------------------------

// Compliant: the two branches of a ternary never render together.
const ternaryBranches = (
  <div>
    {condition ? (
      <a href="/branch/1">Branch</a>
    ) : (
      <a href="/branch/2">Branch</a>
    )}
  </div>
);

// Compliant: an if/else pair returned directly by a function falls back to the enclosing
// function as scope, and the two branches are mutually exclusive.
function Toggle({ condition }) {
  if (condition) {
    return <a href="/toggle/1">Toggle</a>;
  }
  return <a href="/toggle/2">Toggle</a>;
}

// Compliant: a ternary returned directly by a function falls back to the enclosing function as
// scope, and its two branches are mutually exclusive.
function renderAnchor(isHome) {
  return isHome ? <a href="/home">Login</a> : <a href="/">Login</a>;
}

// Reports an issue: the guard's consequent does not always exit (no return/throw), so the
// following link is not actually exclusive with it - both can render on the same pass.
function NotAGuard({ condition }) {
  if (condition) {
    <a href="/notaguard/1">Track</a>;
  //^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  }
  return <a href="/notaguard/2">Track</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 240.}}
}

// Reports an issue: a conditional link is still compared against an unconditional sibling; wrapped in an array so trailing comments sit in expression position.
const conditionalVsBaseline = (
  <div>
    {[
      <a href="/version/1">Version</a>,
    //^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      condition && <a href="/version/2">Version</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 250.}}
    ]}
  </div>
);

// Reports an issue: same case as above with the conditional link written first. Source order
// must not change whether the conflict is detected.
const baselineVsConditional = (
  <div>
    {[
      condition && <a href="/release/1">Release</a>,
                 //^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      <a href="/release/2">Release</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 262.}}
    ]}
  </div>
);

// Reports an issue: two unrelated conditions (isAdmin, loggedIn) are not mutually exclusive -
// both can be true at once, so these can render together with the same text and different targets.
function RoleMenu({ isAdmin, loggedIn }) {
  return (
    <ul>
      {[
        isAdmin && <a href="/admin">Settings</a>,
                 //^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
        loggedIn && <a href="/user">Settings</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 275.}}
      ]}
    </ul>
  );
}

// Reports an issue: both anchors merely follow the same early-return guard (an implicit "else"
// for the unrelated "Retry" link) - they are not mutually exclusive with each other, only each is
// exclusive with the guard's own branch.
function AfterGuard({ hasError }) {
  if (hasError) {
    return <a href="/retry">Retry</a>;
  }
  const first = <a href="/guard/1">Track</a>;
              //^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  logAnalytics('track-shown');
  return <a href="/guard/2">Track</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 290.}}
}

// ---------------------------------------------------------------------------------------------
// No enclosing JSX element: falls back to the nearest enclosing function.
// ---------------------------------------------------------------------------------------------

// Reports an issue: neither anchor has a JSX parent, so both fall back to the enclosing function.
function Footer() {
  <a href="/footer/1">Contact</a>;
//^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  return <a href="/footer/2">Contact</a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 302.}}
}

// Compliant: anchors returned by two different components are never compared.
function FirstWidget() {
  return <a href="/widget/first">Widget</a>;
}
function SecondWidget() {
  return <a href="/widget/second">Widget</a>;
}

// ---------------------------------------------------------------------------------------------
// Known limitations
// ---------------------------------------------------------------------------------------------

// Known limitation (false negative): a local variable's value isn't resolved for the accessible
// name, so the first anchor is excluded and never compared, despite both rendering "Sign Out".
function renderAnchorWithLocalConst(isLoggedIn) {
  const title = 'Sign Out';
  return (
    <>
      <a href="/logout">{title}</a>
      <a href="/help">Sign Out</a>
    </>
  );
}

// Known limitation (false negative): only `.map()`/`.flatMap()` callbacks are treated as rendering
// in their caller's scope, so the `Array.from` callback is its own scope boundary and its anchor is
// never compared with its sibling, despite both rendering "Next page" with different targets.
const arrayFromMapping = (
  <div>
    <a href="/page/1">Next page</a>
    {Array.from({ length: 5 }, () => <a href="/page/next">Next page</a>)}
  </div>
);

// Known limitation (false negative): anchors built with `forEach()` + `push()` (React's documented
// alternative to `.map()`) only reach their JSX position through a variable reference, which the
// upward-only AST scope walk can't follow without data-flow tracking, so they're never compared.
function forEachPushList(pages) {
  const links = [];
  pages.forEach(() => {
    links.push(<a href="/pages/next">Next</a>);
  });
  return (
    <div>
      <a href="/pages/first">Next</a>
      {links}
    </div>
  );
}

// Known limitation (false negative): every switch case is treated as mutually exclusive with the
// others, so a case falling through into the next (likely a forgotten `break`) renders both "Details"
// links with different targets, yet they're never compared.
function switchFallThrough(kind) {
  const items = [];
  switch (kind) {
    case 'full':
      items.push(<a href="/details/full">Details</a>);
    case 'short':
      items.push(<a href="/details/short">Details</a>);
      break;
  }
  return <div>{items}</div>;
}

// Compliant: a braced JSX element as aria-label (a type error with @types/react) is a dynamic
// expression, so the anchor is excluded as unresolvable rather than compared via its text.
const bracedJsxElementAriaLabel = (
  <div>
    <a href="/jsx-label-braced/1" aria-label={<Icon />}>Jsx label</a>
    <a href="/jsx-label-braced/2">Jsx label</a>
  </div>
);

// Known limitation (false positive): a brace-less JSX element as aria-label (`aria-label=<Icon />`)
// resolves to an empty label, so the anchor falls back to its text content and is compared,
// instead of being excluded as unresolvable like the braced form above.
const jsxElementAriaLabel = (
  <div>
    {[
      <a href="/jsx-label/1" aria-label=<Icon />>Jsx label</a>,
    //^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      <a href="/jsx-label/2">Jsx label</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 387.}}
    ]}
  </div>
);

// ---------------------------------------------------------------------------------------------
// aria-labelledby establishes the accessible name, at higher precedence than aria-label and text.
// ---------------------------------------------------------------------------------------------

// Compliant: same visible text, but distinct aria-labelledby references give each link a
// different accessible name (best effort: ids are compared directly, never resolved), mirroring
// the aria-label case above (distinctAriaLabelsSameParent) but for the higher-precedence attribute.
const distinctLabelledbySameParent = (
  <div>
    <span id="post-1-label">Read more about the first post</span>
    <a href="/posts/1" aria-labelledby="post-1-label">Read more</a>
    <span id="post-2-label">Read more about the second post</span>
    <a href="/posts/2" aria-labelledby="post-2-label">Read more</a>
  </div>
);

// Reports an issue: different visible text, but the same aria-labelledby reference gives both
// links the same accessible name - the exact conflict this rule exists to catch. Wrapped in an
// array so the trailing comment sits in expression position rather than raw JSX-children text.
const sameLabelledbyDifferentTarget = (
  <div>
    <span id="cta-label">Get started</span>
    {[
      <a href="/signup" aria-labelledby="cta-label">Sign up</a>,
    //^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
      <a href="/login" aria-labelledby="cta-label">Log in</a>, // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 417.}}
    ]}
  </div>
);

// Compliant: an unresolvable aria-labelledby excludes the anchor even though the visible text
// matches, same conservative treatment as an unresolvable aria-label.
const unresolvableLabelledby = (
  <div>
    <a href="/dynamic-labelledby/1" aria-labelledby={dynamicId}>Same</a>
    <a href="/dynamic-labelledby/2">Same</a>
  </div>
);

// ---------------------------------------------------------------------------------------------
// A hidden ancestor excludes the anchor too, not just the anchor's own hidden attributes.
// ---------------------------------------------------------------------------------------------

// Compliant: without the ancestor check, these two anchors share the same immediate parent and
// the same text with different targets, which would be a conflict - but the whole section is
// aria-hidden, so both are invisible to every user and excluded before ever being compared.
const hiddenByAncestor = (
  <section aria-hidden="true">
    <div>
      <a href="/ancestor-hidden/1">Ancestor hidden</a>
      <a href="/ancestor-hidden/2">Ancestor hidden</a>
    </div>
  </section>
);

// ---------------------------------------------------------------------------------------------
// A nested element's own accessible name (not just <img alt>) overrides its content.
// ---------------------------------------------------------------------------------------------

// A nested <svg aria-label> contributes its own name instead of its (empty) content.
  <a href="/export/csv"><svg aria-label="Export data" /></a>;
//^^^^^^^^^^^^^^^^^^^^^^> {{Link with the same text or label.}}
  <a href="/export/json"><svg aria-label="Export data" /></a>; // Noncompliant {{Use a distinct text or label, or point to the same target for this link and the one on line 454.}}

// Compliant: a nested aria-labelledby makes the anchor's name unresolvable, even though the
// visible text matches - excluded rather than compared via that text, since the two labels
// reference different (unresolved) elements.
const nestedLabelledbyUnresolvable = (
  <div>
    <a href="/save/draft"><span aria-labelledby="save-as-draft">Save</span></a>
    <a href="/save/final"><span aria-labelledby="save-as-final">Save</span></a>
  </div>
);
"#;

const DESTINATION_CASES: &[(&str, &str)] = &[
    // Hand-crafted differential cases from testdata/gen.js (reference: Node v26.12.1).
    ("http://[0:0:0:0:0:0:0:1]/", "http://[::1]/"),
    ("http://[::1]/", "http://[::1]/"),
    ("http://[::ffff:1.2.3.4]/", "http://[::ffff:102:304]/"),
    ("http://[::ffff:102:304]/", "http://[::ffff:102:304]/"),
    ("http://[::0]/", "http://[::]/"),
    ("http://[::]/", "http://[::]/"),
    ("http://[1:0:0:2:0:0:0:3]/", "http://[1:0:0:2::3]/"),
    ("http://[1:0:0:2::3]/", "http://[1:0:0:2::3]/"),
    ("http://[v1.x]/", "http://[v1.x]/"),
    ("http://[$]", "http://[$]"),
    ("ws:[v1.x]/a", "ws:[v1.x]/a"),
    ("foo://[::ZZ]", "foo://[::ZZ]"),
    ("foo://[::1]/x", "foo://[::1]/x"),
    ("http://[1::2::3]/", "http://[1::2::3]/"),
    ("http://[ABCD::EF01]/", "http://[abcd::ef01]/"),
    ("http://%ff/", "http://%ff/"),
    ("/\\%80b", "/\\%80b"),
    ("ws:x(b.org80@}%80", "ws:x(b.org80@}%80"),
    ("http://%41.com/", "http://a.com/"),
    ("http://a b/", "http://a b/"),
    ("http://a^b/", "http://a^b/"),
    ("http://a|b/", "http://a|b/"),
    ("foo:a b  ?q", "foo:a b %20?q"),
    ("foo:a  #h", "foo:a %20"),
    ("foo:- ?", "foo:-%20"),
    ("foo:a  ?q#h", "foo:a %20?q"),
    ("foo:a%20 ?x", "foo:a%20%20?x"),
    ("foo:a \t?q", "foo:a%20?q"),
    ("foo:a ?q", "foo:a%20?q"),
    ("foo: #", "foo:%20"),
    ("http://0x7f.1/", "http://127.0.0.1/"),
    ("http://1.2.3/", "http://1.2.0.3/"),
    ("http://1.2.3.256/", "http://1.2.3.256/"),
    ("http://127.0.0.1:80/", "http://127.0.0.1/"),
    ("https://x:443/p", "http://x/p"),
    ("foo://HOST:8080/a", "foo://HOST:8080/a"),
    ("foo://Ho%41st/", "foo://Ho%41st/"),
    ("file:///C|/x", "file:/C:/x"),
    ("//cdn.example.com/w", "http://cdn.example.com/w"),
    ("  //h/p", "http://h/p"),
    ("https:pricing", "/pricing"),
    ("/a/../b/./c", "/b/c"),
    ("mailto:a@b.c", "mailto:a@b.c"),
    ("javascript:void(0)", "javascript:void(0)"),
    ("#frag", "/"),
    ("?q=1", "/?q=1"),
    ("/app#/x", "/app#/x"),
    ("/app#!x", "/app#!x"),
    ("/p#a", "/p"),
    // Fuzz differential cases from testdata/destination_cases.json.
    ("ws:0`1", "ws://0`1/"),
    ("#", "/"),
    ("::%BB.#", "/::%BB."),
    ("xn_..:xn", "/xn_..:xn"),
    ("[\"ff_foo:", "/[%22ff_foo:"),
    ("::%zzfoo:>/B:", "/::%zzfoo:%3E/B:"),
    ("/..", "/"),
    ("[[file:0", "/[[file:0"),
    ("?ff}", "/?ff}"),
    ("%zz  ::^'file:", "/%zz%20%20::%5E'file:"),
    ("|1.2.3.4\\", "/|1.2.3.4/"),
    ("::1[ws:%41", "/::1[ws:%41"),
    ("file:>\"::1", "file:/%3E%22::1"),
    ("file:", "file:/"),
    ("Bxn%41https::", "/Bxn%41https::"),
    ("..xn", "/..xn"),
    ("ff[#", "/ff["),
    ("http:xn{", "http://xn{/"),
    ("^?\\ff:#", "/%5E?\\ff:"),
    ("https:@", "/@"),
    ("file:]80", "file:/]80"),
    ("//%zz1`/.", "//%zz1`/."),
    ("#ff?`.^.", "/"),
    ("\\x.com- .>#", "/x.com-%20.%3E"),
    ("..x.com#80^%|", "/..x.com"),
    ("https:<", "/%3C"),
    ("file:%1-::ff`", "file:/%1-::ff%60"),
    ("//]a ::%zz", "//]a ::%zz"),
    ("..\"#|..", "/..%22"),
    ("]..%zz", "/]..%zz"),
    ("?^^|foo:B]", "/?^^|foo:B]"),
    ("]x.coma//", "/]x.coma//"),
    ("::1%zz0%https:}", "/::1%zz0%https:%7D"),
    ("x.com|#80%//[", "/x.com|"),
    ("{..%41", "/%7B..%41"),
    ("_\\`1.2.3.4[", "/_/%601.2.3.4["),
    ("http:x.com//", "http://x.com//"),
    ("..\"~a", "/..%22~a"),
    ("1.2.3.4%zz//~foo:{0", "/1.2.3.4%zz//~foo:%7B0"),
    ("../{-#::1:", "/%7B-"),
    ("file:x.com%]", "file:/x.com%]"),
    ("@%41ws:", "/@%41ws:"),
    ("xn'%zz..1", "/xn'%zz..1"),
    (">[\"http:<|'", "/%3E[%22http:%3C|'"),
    ("}//|-", "/%7D//|-"),
    ("~ff?]#", "/~ff?]"),
    ("80http:file::://1.2.3.4", "/80http:file::://1.2.3.4"),
    ("..axnhttp:/%41..", "/..axnhttp:/%41.."),
    ("/::1.2.3.4-x.com\\xn", "/::1.2.3.4-x.com/xn"),
    (">file:~", "/%3Efile:~"),
    ("]~#[x.com", "/]~"),
    ("'B{`^ws:", "/'B%7B%60%5Ews:"),
    ("-//::1", "/-//::1"),
    ("[afile:-file:\"ff", "/[afile:-file:%22ff"),
    ("%?", "/%"),
    ("..  \" \\\\", "/..%20%20%22%20//"),
    ("\\::::1", "/::::1"),
    ("\\\\1\"..", "http://1\"../"),
    ("Bhttp:x.com1", "bhttp:x.com1"),
    ("//foo:_]x.comws:::1", "//foo:_]x.comws:::1"),
    (" - _http:ff", "/-%20_http:ff"),
    ("#}@", "/"),
    ("80#1[", "/80"),
    (" //'\\80::1", "http://'/80::1"),
    ("http:a/ff`:}", "http://a/ff%60:%7D"),
    ("\\.80", "/.80"),
    ("[\\", "/[/"),
    (" ..:http:1@}", "/..:http:1@%7D"),
    (" #%zz", "/"),
    ("-x.comBfoo:_{#", "/-x.comBfoo:_%7B"),
    ("80https:https:::1<ff", "/80https:https:::1%3Cff"),
    ("a} #//", "/a%7D%20#//"),
    ("file:.ws:|x.com{|", "file:/.ws:|x.com%7B|"),
    ("'B\\.\"11.2.3.4", "/'B/.%2211.2.3.4"),
    ("1.2.3.4'\\", "/1.2.3.4'/"),
    ("800xn..\"", "/800xn..%22"),
    ("....@..~}ff", "/....@..~%7Dff"),
    ("{ffhttp:", "/%7Bffhttp:"),
    ("\"http:/::?|80", "/%22http:/::?|80"),
    ("ws: ^`\"B..", "ws: ^`\"B.."),
    ("~http:-..~'%41", "/~http:-..~'%41"),
    ("a://", "a:"),
    ("ws:0", "ws://0.0.0.0/"),
    ("http:ws:\\1ff", "http://ws/1ff"),
];

#[test]
fn test_links_identical_texts_different_targets() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "links-identical-texts-different-targets",
        &[
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-hidden={true}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" style={{ display: 'NONE' }}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <div><a href="/a">Same</a></div>
            <div><a href="/b">Same</a></div>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          const helper = () => <a href="/a">Same</a>;
          const b = <a href="/b">Same</a>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          function StatusLink({ status }) {
            switch (status) {
              case 'a':
                return <a href="/status/a">Status</a>;
              default:
                return <a href="/status/b">Status</a>;
            }
          }
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-label={dynamicLabel}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/posts/1" aria-label={`Read more about ${a.title}`}>Read more</a>
            <a href="/posts/2" aria-label={`Read more about ${b.title}`}>Read more</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-labelledby="x" aria-label="A">One</a>
            <a href="/a" aria-labelledby="x" aria-label="B">Two</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-labelledby={dynamicId}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a {...linkProps} href="/a">Same</a>
            <a href="/b" aria-labelledby="x">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <section aria-hidden="true">
            <div>
              <a href="/a">Same</a>
              <a href="/b">Same</a>
            </div>
          </section>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div hidden>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div style={{ display: 'none' }}>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div {...{ hidden: true }}>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div {...spreadProps}>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <section aria-hidden="true">
            <article>
              <div>
                <a href="/a">Same</a>
                <a href="/b">Same</a>
              </div>
            </article>
          </section>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a"><span aria-labelledby="l1">Save</span></a>
            <a href="/b"><span aria-labelledby="l2">Save</span></a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a"><svg aria-label="Download" /></a>
            <a href="/b"><svg aria-label="Share" /></a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            {a ? <a href="/1">D</a> : b ? <a href="/2">D</a> : <a href="/3">D</a>}
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          function F(a, b) {
            if (a) return <a href="/1">D</a>;
            if (b) return <a href="/2">D</a>;
            return <a href="/3">D</a>;
          }
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href={`/a`}>Same</a>
            <a href="/a">Same</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-label={`Read more`}>One</a>
            <a href="/a" aria-label="Read more">Two</a>
          </div>;
        "#,
            ),
            ValidCase::tsx(
                r#"
          <div>
            <a href="/a">{`Read more`}</a>
            <a href="/a">Read more</a>
          </div>;
        "#,
            ),
        ],
        &[
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-hidden={false}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" hidden={false}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" hidden={dynamicHidden}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" hidden={Boolean(0)}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" style={dynamicStyle}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            {items.map(() => <a href="/inside-map">Same</a>)}
            <a href="/outside-map">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            {cond ? <a href="/a">Same</a> : <a href="/b">Same</a>}
            {isAdmin && <a href="/a">Same</a>}
          </div>;
        "#,
                vec![ExpectedError::line("identicalTextDifferentTarget", 4)],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-label="">Same</a>
            <a href="/b" aria-label="">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-labelledby="x" aria-label="A">One</a>
            <a href="/b" aria-labelledby="x" aria-label="B">Two</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-labelledby="" aria-label="Same">One</a>
            <a href="/b" aria-label="Same">Two</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div aria-hidden={dynamicHidden}>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div style={wrapperStyle}>
            <a href="/a">Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a"><span aria-labelledby="">Save</span></a>
            <a href="/b"><span aria-labelledby="">Save</span></a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a"><svg aria-label="Download" /></a>
            <a href="/b"><svg aria-label="Download" /></a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href={`/a`}>Same</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a" aria-label={`Same`}>One</a>
            <a href="/b" aria-label="Same">Two</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                r#"
          <div>
            <a href="/a">{`Same`}</a>
            <a href="/b">Same</a>
          </div>;
        "#,
                vec![ExpectedError::id("identicalTextDifferentTarget")],
            ),
            InvalidCase::tsx(
                CB_FIXTURE_TSX,
                vec![
                    ExpectedError::line("identicalTextDifferentTarget", 4).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 2.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 9).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 7.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 18).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 16.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 23).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 21.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 28).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 26.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 37).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 35.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 42).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 40.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 51).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 49.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 60).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 58.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 78).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 76.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 87).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 85.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 92).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 90.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 97).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 95.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 115).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 113.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 117).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 115.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 119).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 117.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 153).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 151.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 201).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 199.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 243).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 240.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 252).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 250.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 264).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 262.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 277).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 275.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 293).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 290.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 304).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 302.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 389).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 387.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 419).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 417.",
                    ),
                    ExpectedError::line("identicalTextDifferentTarget", 456).with_description(
                        "Use a distinct text or label, or point to the same target for this link and the one on line 454.",
                    ),
                ],
            ),
        ],
    );
}

#[test]
fn test_links_identical_texts_different_targets_secondary_locations() {
    let dir = minimal_fixture_dir();
    let cwd = dir.to_string_lossy().replace('\\', "/");
    let path = format!("{}/__secondary_check.tsx", cwd.trim_end_matches('/'));
    let code = concat!(
        "<a href=\"/docs/react\">Documentation</a>;\n",
        "<a href=\"/docs/vue\">Documentation</a>;\n",
    );

    let mut overrides = OrderedMap::default();
    overrides.insert(path.clone(), code.to_owned());
    let payload = Payload {
        configs: vec![Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule {
                name: "links-identical-texts-different-targets".into(),
                options: Value::Null,
            }],
        }],
        source_overrides: overrides,
        report_syntactic: false,
        report_semantic: false,
    };
    let frames = headless::run_payload(payload, Options::default(), cwd)
        .expect("engine should run links-identical-texts-different-targets");

    let diagnostics: Vec<_> = frames
        .into_iter()
        .filter_map(|(ty, val)| (ty == MessageType::Diagnostic).then_some(val))
        .collect();
    assert_eq!(diagnostics.len(), 1);

    let Value::Object(obj) = &diagnostics[0] else {
        panic!("diagnostic must be JSON object");
    };
    let Some(Value::Object(primary_range)) = obj.get("range") else {
        panic!("diagnostic missing primary range");
    };
    let primary_pos = match primary_range.get("pos") {
        Some(Value::Integer(n)) => *n as usize,
        Some(Value::Number(n)) => *n as usize,
        other => panic!("unexpected primary pos: {other:?}"),
    };
    let primary_end = match primary_range.get("end") {
        Some(Value::Integer(n)) => *n as usize,
        Some(Value::Number(n)) => *n as usize,
        other => panic!("unexpected primary end: {other:?}"),
    };
    assert_eq!(&code[primary_pos..primary_end], "<a href=\"/docs/vue\">");

    let Some(Value::Array(labeled)) = obj.get("labeled_ranges") else {
        panic!("diagnostic missing labeled_ranges: {obj:?}");
    };
    assert_eq!(labeled.len(), 1);
    let Value::Object(sec) = &labeled[0] else {
        panic!("secondary location must be JSON object");
    };
    assert_eq!(
        sec.get("label"),
        Some(&Value::String("Link with the same text or label.".to_owned()))
    );
    let Some(Value::Object(sec_range)) = sec.get("range") else {
        panic!("secondary location missing range");
    };
    let sec_pos = match sec_range.get("pos") {
        Some(Value::Integer(n)) => *n as usize,
        Some(Value::Number(n)) => *n as usize,
        other => panic!("unexpected secondary pos: {other:?}"),
    };
    let sec_end = match sec_range.get("end") {
        Some(Value::Integer(n)) => *n as usize,
        Some(Value::Number(n)) => *n as usize,
        other => panic!("unexpected secondary end: {other:?}"),
    };
    assert_eq!(&code[sec_pos..sec_end], "<a href=\"/docs/react\">");
}

#[test]
fn test_normalize_destination_differential() {
    for &(input, expected) in DESTINATION_CASES {
        let actual = normalize_destination(input);
        assert_eq!(
            actual, expected,
            "normalize_destination({input:?}) = {actual:?}, expected {expected:?}"
        );
    }
}
