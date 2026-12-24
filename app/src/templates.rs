// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Starting points: common accounts and devices with their usual ways in, so
//! a map does not start from an empty page.
//!
//! Each template is one resource with the routes that usually reach it, and
//! brings the resources those routes need, with their own routes. IDs are
//! fixed, so templates share what they have in common: the email account and
//! the bank account both use the one `phone-number`. A resource or route
//! already in the map is kept as it is.
//!
//! These are generic patterns, not facts about any provider: the user is
//! meant to rename, remove and add until the map matches their accounts.

/// A route a template adds: it reaches the template's resource when all of
/// `needs` are available.
#[derive(Debug, PartialEq, Eq)]
pub struct RouteSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub needs: &'static [&'static str],
}

/// One resource and the routes that usually reach it.
#[derive(Debug, PartialEq, Eq)]
pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    /// What the template adds, in one line, for its button.
    pub summary: &'static str,
    pub routes: &'static [RouteSpec],
}

/// Every template, in the order the menu shows them: the accounts people
/// worry about first, then what they depend on.
pub const TEMPLATES: &[Template] = &[
    Template {
        id: "email",
        label: "Email account",
        summary: "Password and 2FA sign-in; recovery by text message or backup code",
        routes: &[
            RouteSpec {
                id: "email-login",
                label: "Sign in with password and 2FA",
                needs: &["password-manager", "authenticator"],
            },
            RouteSpec {
                id: "email-sms-recovery",
                label: "Recover by text message",
                needs: &["phone-number"],
            },
            RouteSpec {
                id: "email-code-recovery",
                label: "Recover with a backup code",
                needs: &["recovery-codes"],
            },
        ],
    },
    Template {
        id: "bank",
        label: "Bank account",
        summary: "Password and a code by text message; or a branch with an ID",
        routes: &[
            RouteSpec {
                id: "bank-login",
                label: "Sign in with password and SMS code",
                needs: &["password-manager", "phone-number"],
            },
            RouteSpec {
                id: "bank-branch",
                label: "Visit a branch with an ID",
                needs: &["id-document"],
            },
        ],
    },
    Template {
        id: "cloud",
        label: "Cloud account",
        summary: "Password and 2FA sign-in; reset through the email account",
        routes: &[
            RouteSpec {
                id: "cloud-login",
                label: "Sign in with password and 2FA",
                needs: &["password-manager", "authenticator"],
            },
            RouteSpec {
                id: "cloud-email-reset",
                label: "Reset through the email account",
                needs: &["email"],
            },
        ],
    },
    Template {
        id: "password-manager",
        label: "Password manager",
        summary: "Unlocked with the master password; or the printed emergency kit",
        routes: &[
            RouteSpec {
                id: "password-manager-unlock",
                label: "Unlock with the master password",
                needs: &["master-password"],
            },
            RouteSpec {
                id: "password-manager-kit",
                label: "Restore from the emergency kit",
                needs: &["emergency-kit"],
            },
        ],
    },
    Template {
        id: "authenticator",
        label: "Authenticator app",
        summary: "The 2FA codes, opened on the phone",
        routes: &[RouteSpec {
            id: "authenticator-on-phone",
            label: "Open the app on the phone",
            needs: &["phone"],
        }],
    },
    Template {
        id: "phone-number",
        label: "Phone number (SIM)",
        summary: "Text messages; a new SIM from the carrier with an ID",
        routes: &[RouteSpec {
            id: "phone-number-new-sim",
            label: "New SIM at the carrier's shop",
            needs: &["id-document"],
        }],
    },
    Template {
        id: "phone",
        label: "Phone",
        summary: "The device itself",
        routes: &[],
    },
    Template {
        id: "master-password",
        label: "Master password (memorized)",
        summary: "Something only you know",
        routes: &[],
    },
    Template {
        id: "emergency-kit",
        label: "Printed emergency kit",
        summary: "The password manager's recovery sheet",
        routes: &[],
    },
    Template {
        id: "recovery-codes",
        label: "Printed backup codes",
        summary: "One-time codes kept on paper",
        routes: &[],
    },
    Template {
        id: "id-document",
        label: "ID document",
        summary: "Passport or identity card",
        routes: &[],
    },
];

/// How many templates the empty map's card offers: the accounts and the
/// things most of them need. The Add menu has them all.
pub const FEATURED: usize = 6;

/// The template whose resource has `id`.
#[must_use]
pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}

/// `template` and every template its routes need, each once, dependencies
/// first: the order to add their resources and routes in.
#[must_use]
pub fn closure(template: &'static Template) -> Vec<&'static Template> {
    fn visit(template: &'static Template, out: &mut Vec<&'static Template>) {
        if out.iter().any(|seen| seen.id == template.id) {
            return;
        }
        // Mark it first, so a cycle between templates would stop here.
        out.push(template);
        for route in template.routes {
            for need in route.needs {
                if let Some(dependency) = find(need) {
                    visit(dependency, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    visit(template, &mut out);
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_need_is_a_template() {
        for template in TEMPLATES {
            for route in template.routes {
                assert!(!route.needs.is_empty(), "{}", route.id);
                for need in route.needs {
                    assert!(find(need).is_some(), "{} needs unknown {need}", route.id);
                }
            }
        }
    }

    #[test]
    fn ids_are_unique_across_resources_and_routes() {
        let mut seen = HashSet::new();
        for template in TEMPLATES {
            assert!(seen.insert(template.id), "{}", template.id);
            for route in template.routes {
                assert!(seen.insert(route.id), "{}", route.id);
            }
        }
    }

    #[test]
    fn the_closure_brings_dependencies_once_and_first() {
        let email = find("email").unwrap_or_else(|| unreachable!());
        let all: Vec<&str> = closure(email).iter().map(|t| t.id).collect();
        assert_eq!(all.last(), Some(&"email"));
        for needed in [
            "password-manager",
            "master-password",
            "emergency-kit",
            "authenticator",
            "phone",
            "phone-number",
            "id-document",
            "recovery-codes",
        ] {
            assert_eq!(
                all.iter().filter(|id| **id == needed).count(),
                1,
                "{needed}"
            );
        }
        let position = |id| all.iter().position(|seen| *seen == id);
        assert!(position("phone") < position("authenticator"));
        assert_eq!(
            closure(find("phone").unwrap_or_else(|| unreachable!())).len(),
            1
        );
    }
}
