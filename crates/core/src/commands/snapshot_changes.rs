use crate::refs::ref_full_predicate::FullPredicate;
use crate::refs::refs_store::RefStore;
use crate::tree::state;
use crate::{AppError, CommandContext, RefEntry, RefMap};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};

/// Compare controls only after the baseline's owner and tree options match.
/// The current refs are still in memory, including their verified scopes.
pub(super) fn attach(
    body: &mut Value,
    since: &str,
    current: &RefMap,
    context: &CommandContext,
) -> Result<(), AppError> {
    let Some(current_id) = body["snapshot_id"].as_str() else {
        return Ok(());
    };
    let store = RefStore::for_session(context.session_id())?;
    let before = store.load_snapshot(since)?;
    body["changes"] = compare(before.entries(), current.entries(), current_id);
    Ok(())
}

/// An owned dialog can precede its parent in the tree. Match the stable
/// fields and ancestor scope used by ref resolution.
fn key(entry: &RefEntry) -> (FullPredicate<'_>, &crate::ScopeChain) {
    (FullPredicate::of_entry(entry), &entry.scope.chain)
}

fn condition(entry: &RefEntry) -> Value {
    let states = &entry.capabilities.states;
    let value = entry
        .identity
        .value
        .as_ref()
        .filter(|_| !state::has_state(states, state::SECURE));
    json!({ "value": value, "states": states })
}

/// Refs are allocated depth-first, so their numbers give document order.
fn in_document_order<'a>(
    entries: impl Iterator<Item = (&'a str, &'a RefEntry)>,
) -> Vec<(&'a str, &'a RefEntry)> {
    let mut ordered: Vec<(&str, &RefEntry)> = entries.collect();
    ordered.sort_by_key(|(id, _)| {
        id.trim_start_matches("@e")
            .parse::<u64>()
            .unwrap_or(u64::MAX)
    });
    ordered
}

fn compare<'a>(
    before: impl Iterator<Item = (&'a str, &'a RefEntry)>,
    after: impl Iterator<Item = (&'a str, &'a RefEntry)>,
    snapshot_id: &str,
) -> Value {
    let mut old: HashMap<_, VecDeque<&RefEntry>> = HashMap::new();
    for (_, entry) in in_document_order(before) {
        old.entry(key(entry)).or_default().push_back(entry);
    }
    let (mut added, mut changed, mut unchanged) = (Vec::new(), Vec::new(), 0usize);
    for (id, entry) in in_document_order(after) {
        let reference = format!("@{snapshot_id}:{}", id.trim_start_matches('@'));
        let summary = json!({
            "ref": reference,
            "role": entry.identity.role,
            "name": entry.identity.name,
        });
        match old.get_mut(&key(entry)).and_then(VecDeque::pop_front) {
            None => added.push(summary),
            Some(previous) if condition(previous) != condition(entry) => changed.push(json!({
                "ref": reference,
                "role": entry.identity.role,
                "name": entry.identity.name,
                "before": condition(previous),
                "after": condition(entry),
            })),
            Some(_) => unchanged += 1,
        }
    }
    let removed: Vec<Value> = old
        .into_values()
        .flatten()
        .map(|entry| json!({ "role": entry.identity.role, "name": entry.identity.name }))
        .collect();
    json!({
        "added": added,
        "removed": removed,
        "changed": changed,
        "unchanged": unchanged,
    })
}

#[cfg(test)]
#[path = "snapshot_changes_tests.rs"]
mod tests;
