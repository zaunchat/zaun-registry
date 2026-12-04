//! The list of bot-repo templates `zreg init` writes. The files live in `templates/bot-repo/`
//! at the repository root (MIT licensed); `templates/README.md` there maps each to its path.

use zaun_registry::spec::Profile;

use super::Template;

/// Every template, in the order they are written. Entries that share a `path` have
/// different profiles, so each profile writes each path once.
pub const TEMPLATES: &[Template] = &[
    Template {
        path: ".github/workflows/validate.yml",
        contents: include_str!("../../../../../templates/bot-repo/.github/workflows/validate.yml"),
        profile: None,
    },
    Template {
        path: ".github/workflows/publish.yml",
        contents: include_str!("../../../../../templates/bot-repo/.github/workflows/publish.yml"),
        profile: None,
    },
    Template {
        path: ".gitignore",
        contents: include_str!("../../../../../templates/bot-repo/gitignore"),
        profile: None,
    },
    Template {
        path: ".github/PULL_REQUEST_TEMPLATE.md",
        contents: include_str!(
            "../../../../../templates/bot-repo/.github/PULL_REQUEST_TEMPLATE.md"
        ),
        profile: None,
    },
    Template {
        path: ".github/ISSUE_TEMPLATE/config.yml",
        contents: include_str!(
            "../../../../../templates/bot-repo/.github/ISSUE_TEMPLATE/config.yml"
        ),
        profile: None,
    },
    Template {
        path: ".github/ISSUE_TEMPLATE/report-a-bot.yml",
        contents: include_str!(
            "../../../../../templates/bot-repo/.github/ISSUE_TEMPLATE/report-a-bot.yml"
        ),
        profile: None,
    },
    Template {
        path: ".github/ISSUE_TEMPLATE/publisher-dispute.yml",
        contents: include_str!(
            "../../../../../templates/bot-repo/.github/ISSUE_TEMPLATE/publisher-dispute.yml"
        ),
        profile: None,
    },
    Template {
        path: ".github/CODEOWNERS",
        contents: include_str!("../../../../../templates/bot-repo/.github/CODEOWNERS"),
        profile: Some(Profile::Community),
    },
    Template {
        path: ".github/CODEOWNERS",
        contents: include_str!("../../../../../templates/bot-repo/profiles/official/CODEOWNERS"),
        profile: Some(Profile::Official),
    },
    Template {
        path: ".github/CODEOWNERS",
        contents: include_str!("../../../../../templates/bot-repo/profiles/private/CODEOWNERS"),
        profile: Some(Profile::Private),
    },
    Template {
        path: "CONTRIBUTING.md",
        contents: include_str!("../../../../../templates/bot-repo/CONTRIBUTING.md"),
        profile: Some(Profile::Community),
    },
    Template {
        path: "CONTRIBUTING.md",
        contents: include_str!(
            "../../../../../templates/bot-repo/profiles/official/CONTRIBUTING.md"
        ),
        profile: Some(Profile::Official),
    },
    Template {
        path: "CONTRIBUTING.md",
        contents: include_str!(
            "../../../../../templates/bot-repo/profiles/private/CONTRIBUTING.md"
        ),
        profile: Some(Profile::Private),
    },
    Template {
        path: "README.md",
        contents: include_str!("../../../../../templates/bot-repo/README.md"),
        profile: None,
    },
    Template {
        path: "SECURITY.md",
        contents: include_str!("../../../../../templates/bot-repo/SECURITY.md"),
        profile: None,
    },
];
