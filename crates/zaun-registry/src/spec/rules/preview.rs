//! Rules across the steps and components of a preview.

use std::collections::HashSet;

use zaun_community_protocol::limits::COMPONENTS_TOTAL;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::preview::{PreviewComponent as C, PreviewMessage};
use crate::spec::{Preview, Step};

fn fail(message: impl Into<String>) -> Result<(), Diagnostic> {
    Err(Diagnostic::error(ErrorCode::Preview, message))
}

/// Calls `f` on `c` and every component inside it.
fn visit<'a>(c: &'a C, f: &mut dyn FnMut(&'a C)) {
    f(c);
    let children: Vec<&C> = match c {
        C::ActionRow(r) => r.components.iter().collect(),
        C::Section(s) => s.components.iter().chain([&*s.accessory]).collect(),
        C::Container(k) => k.components.iter().collect(),
        C::Label(l) => vec![&*l.component],
        _ => Vec::new(),
    };
    for child in children {
        visit(child, f);
    }
}

/// The `custom_id`s a click (buttons), a select (selects) or a submit (inputs) may name.
#[derive(Default)]
struct Targets<'a> {
    buttons: HashSet<&'a str>,
    selects: HashSet<&'a str>,
    inputs: HashSet<&'a str>,
    count: usize,
}

fn targets<'a>(components: &'a [C]) -> Result<Targets<'a>, Diagnostic> {
    let mut t = Targets::default();
    let mut bad = None;
    for c in components {
        visit(c, &mut |c| {
            t.count += 1;
            match c {
                C::Button(b) => {
                    let link = b.style.get() == 5;
                    if link != b.url.is_some() || link == b.custom_id.is_some() {
                        bad =
                            Some("a style 5 button has a url and no custom_id; others the reverse");
                    }
                    t.buttons.extend(b.custom_id.as_ref().map(|id| id.as_str()));
                }
                C::StringSelect(s) => _ = t.selects.insert(s.custom_id.as_str()),
                C::UserSelect(s)
                | C::RoleSelect(s)
                | C::MentionableSelect(s)
                | C::ChannelSelect(s) => {
                    t.selects.insert(s.custom_id.as_str());
                }
                C::TextInput(i) => _ = t.inputs.insert(i.custom_id.as_str()),
                C::RadioGroup(r) => _ = t.inputs.insert(r.custom_id.as_str()),
                C::CheckboxGroup(g) => _ = t.inputs.insert(g.custom_id.as_str()),
                C::Checkbox(b) => _ = t.inputs.insert(b.custom_id.as_str()),
                _ => {}
            }
        });
    }
    if let Some(why) = bad {
        return Err(Diagnostic::error(ErrorCode::Preview, why));
    }
    if t.count > COMPONENTS_TOTAL {
        return Err(Diagnostic::error(
            ErrorCode::Preview,
            "more than 40 components in one message",
        ));
    }
    Ok(t)
}

/// Clicks and selects name a component of the bot's last message; a submit follows a modal
/// and names its inputs; buttons are consistent; no message has more than 40 components.
pub(super) fn check(preview: &Preview) -> Result<(), Diagnostic> {
    let mut last: Option<Targets<'_>> = None;
    let mut modal: Option<Targets<'_>> = None;
    for (i, step) in preview.steps.iter().enumerate() {
        let n = i + 1;
        match step {
            Step::BotMessage { message, .. } => last = Some(message_targets(message)?),
            Step::Modal { modal: m } => modal = Some(targets(&m.components)?),
            Step::Click { custom_id }
                if !last
                    .as_ref()
                    .is_some_and(|t| t.buttons.contains(custom_id.as_str())) =>
            {
                return fail(format!(
                    "step {n}: no button `{custom_id}` in the bot's last message"
                ));
            }
            Step::Select { custom_id, .. }
                if !last
                    .as_ref()
                    .is_some_and(|t| t.selects.contains(custom_id.as_str())) =>
            {
                return fail(format!(
                    "step {n}: no select `{custom_id}` in the bot's last message"
                ));
            }
            Step::Submit { values } => {
                let Some(open) = modal.take() else {
                    return fail(format!("step {n}: a submit must follow a modal"));
                };
                if let Some(v) = values
                    .iter()
                    .find(|v| !open.inputs.contains(v.custom_id.as_str()))
                {
                    return fail(format!(
                        "step {n}: the modal has no input `{}`",
                        v.custom_id
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn message_targets(message: &PreviewMessage) -> Result<Targets<'_>, Diagnostic> {
    targets(&message.components)
}
