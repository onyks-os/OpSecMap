// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency sheet: what to do after each loss, on a page to print and
//! read when the computer or the phone is the thing that is gone.
//!
//! The steps are the library's [`recovery_plan`]. The page is one HTML file
//! without scripts or links, so opening it contacts nobody, and every name from
//! the map is escaped.

use std::fmt::Write as _;

use opsecmap::{recovery_plan, RecoveryPlan, ResourceId, RouteId};

use crate::editor::{Editor, Role};
use crate::svg::escape;

const HEAD: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Emergency sheet</title>
<style>
body { font: 11pt/1.45 sans-serif; color: #000; background: #fff; max-width: 42rem; margin: 2rem auto; padding: 0 1rem; }
h1 { font-size: 20pt; margin: 0 0 .5rem; }
h2 { font-size: 14pt; margin: 0 0 .4rem; }
section { border: 1px solid #000; border-radius: 6px; padding: .8rem 1rem; margin: 1rem 0; break-inside: avoid; }
ol { margin: .4rem 0; padding-left: 1.6rem; }
li { margin: .5rem 0; }
p { margin: .4rem 0; }
.gone { border-left: 4px solid #000; padding-left: .6rem; }
.small { font-size: 9.5pt; }
@page { margin: 1.5cm; }
@media print { body { margin: 0; max-width: none; padding: 0; } }
</style>
</head>
<body>
"#;

/// The sheet for the editor's map and scenario, as an HTML page. `None` if the
/// scenario has nothing at the start: then there is nothing to lose.
#[must_use]
pub fn page(editor: &Editor) -> Option<String> {
    let with_role = |role| {
        let resources = editor.map().resources().iter().map(opsecmap::Resource::id);
        resources
            .filter(|id| editor.role(id) == role)
            .collect::<Vec<_>>()
    };
    let (have, lost) = (with_role(Role::Initial), with_role(Role::Excluded));
    if have.is_empty() {
        return None;
    }
    let labels = |ids: &[&ResourceId]| escape(&editor.labels_of(ids.iter().copied()));

    let mut out = HEAD.to_string();
    out.push_str("<h1>Emergency sheet</h1>\n<p>Printed on: ______________</p>\n");
    let _ = writeln!(
        out,
        "<p>Find what you lost and follow the steps in order. Each part assumes that you \
         still have the rest of: {}.</p>",
        labels(&have)
    );
    if !lost.is_empty() {
        let _ = writeln!(
            out,
            "<p>Already lost when this sheet was made: {}.</p>",
            labels(&lost)
        );
    }

    let mut harmless = Vec::new();
    for (name, _) in editor.group_losses() {
        let groups = editor.map().groups().iter();
        for group in groups.filter(|group| group.name() == name) {
            let title = format!("{name} (all of it)");
            let what = editor.labels_of(group.members());
            if !section(&mut out, editor, &title, Some(&what), group.members()) {
                harmless.push(title);
            }
        }
    }
    for id in have {
        let title = editor.label_of(id);
        if !section(&mut out, editor, title, None, std::slice::from_ref(id)) {
            harmless.push(title.to_string());
        }
    }
    if !harmless.is_empty() {
        let _ = writeln!(
            out,
            "<p>Losing one of these alone closes nothing: {}.</p>",
            escape(&harmless.join(", "))
        );
    }
    out.push_str(
        "<p class=\"small\">Made with OpSecMap from a map of accounts and devices. It says what \
         the map says: nobody checked these steps with the providers. Try them before you need \
         them, and print a new sheet when something changes.</p>\n</body>\n</html>\n",
    );
    Some(out)
}

/// Writes what to do if `lost` are lost. Returns false, and writes nothing, if
/// nothing depends on them.
fn section(
    out: &mut String,
    editor: &Editor,
    title: &str,
    contents: Option<&str>,
    lost: &[ResourceId],
) -> bool {
    let Some(RecoveryPlan { steps, unreachable }) = editor
        .scenario()
        .and_then(|scenario| recovery_plan(editor.map(), scenario, lost).ok())
    else {
        return false;
    };
    if steps.is_empty() && unreachable.is_empty() {
        return false;
    }
    let _ = writeln!(out, "<section>\n<h2>If you lose: {}</h2>", escape(title));
    if let Some(contents) = contents {
        let _ = writeln!(out, "<p>Gone together: {}.</p>", escape(contents));
    }
    if !steps.is_empty() {
        out.push_str("<ol>\n");
        for step in &steps {
            let _ = write!(
                out,
                "<li>☐ <strong>{}</strong>: {}",
                escape(editor.label_of(&step.resource)),
                way(editor, &step.route)
            );
            for other in &step.others {
                let _ = write!(
                    out,
                    "<br><span class=\"small\">Or: {}</span>",
                    way(editor, other)
                );
            }
            out.push_str("</li>\n");
        }
        out.push_str("</ol>\n");
    }
    if !unreachable.is_empty() {
        let _ = writeln!(
            out,
            "<p class=\"gone\"><strong>No way back in is written in the map for:</strong> {}.</p>",
            escape(&editor.labels_of(&unreachable))
        );
    }
    out.push_str("</section>\n");
    true
}

/// A route by name, and what it needs.
fn way(editor: &Editor, route: &RouteId) -> String {
    let needs = editor
        .map()
        .find_route(route)
        .map(|route| editor.labels_of(route.prerequisites()));
    escape(&format!(
        "{}. You need: {}.",
        editor.route_label_of(route),
        needs.unwrap_or_default()
    ))
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use opsecmap::ResourceId;

    use super::page;
    use crate::editor::{Editor, Role};

    fn id(value: &str) -> ResourceId {
        ResourceId::new(value.to_string()).expect("valid")
    }

    fn email() -> Editor {
        let mut editor = Editor::default();
        let template = crate::templates::find("email").expect("exists");
        editor.apply_template(template).expect("fits");
        for have in ["phone", "id-document", "recovery-codes", "master-password"] {
            editor.set_role(&id(have), Role::Initial);
        }
        editor
    }

    /// The part of the page about `title`.
    fn part<'a>(page: &'a str, title: &str) -> &'a str {
        let start = page
            .find(&format!("If you lose: {title}</h2>"))
            .expect("there");
        let rest = &page[start..];
        &rest[..rest.find("</section>").expect("closed")]
    }

    #[test]
    fn each_loss_has_its_steps_and_what_stays_closed() {
        let page = page(&email()).expect("something to lose");
        let phone = part(&page, "Phone");
        assert!(phone.contains("<strong>Email account</strong>: Recover with a backup code."));
        assert!(phone.contains("Or: Recover by text message."), "{phone}");
        assert!(phone.contains("written in the map for:</strong> Authenticator app."));
    }

    #[test]
    fn things_kept_together_have_their_own_part() {
        let mut editor = email();
        editor
            .add_group("Bag", &["phone", "id-document", "recovery-codes"].map(id))
            .expect("fits");
        let page = page(&editor).expect("something to lose");
        let bag = part(&page, "Bag (all of it)");
        assert!(bag.contains("Gone together: Phone, ID document, Printed backup codes."));
        assert!(bag.contains("Email account"), "{bag}");
        assert!(!bag.contains("<ol>"), "nothing is left to do: {bag}");
    }

    #[test]
    fn names_from_the_map_cannot_become_markup() {
        let mut editor = email();
        let script = "<script>alert('x')</script>";
        for name in ["phone", "email"] {
            editor.rename(&id(name), script).expect("a valid label");
        }
        editor
            .add_group("<img src=x>", &[id("phone")])
            .expect("a valid name");
        let page = page(&editor).expect("something to lose");
        assert!(!page.contains("<script") && !page.contains("<img"));
        assert!(page.contains("&lt;script&gt;"));
    }

    #[test]
    fn a_scenario_that_starts_from_nothing_has_no_sheet() {
        assert!(page(&Editor::default()).is_none());
    }
}
