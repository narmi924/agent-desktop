//! Starts an application the Start menu lists, named by its id, its display
//! name or its executable's file name. An absolute path, and a bare program
//! name found in the system directories, keep their own launch path.

use std::path::Path;

use agent_desktop_core::{
    AdapterError, Deadline, ErrorCode, InteractionLease, system::launch_options::LaunchOptions,
    system::launch_result::LaunchResult,
};

use super::super::app_catalog::{self, CatalogEntry, CatalogTarget, Lookup, ProgramTarget};
use super::super::launch_path::{launch_identifier, resolve_executable, validate_launch_options};

const CANDIDATE_LIMIT: usize = 8;

/// The launch of the Start menu entry `id` names, for an `id` that
/// `handled_by_path` leaves to this catalog.
pub(super) fn launch_installed(
    id: &str,
    options: &LaunchOptions,
    parent_deadline: Deadline,
    lease: InteractionLease,
) -> Result<LaunchResult, AdapterError> {
    validate_launch_options(options).map_err(super::before_launch)?;
    let deadline = super::launch_deadline(parent_deadline, options);
    deadline.ensure_remaining().map_err(super::before_launch)?;
    let entries = app_catalog::load(deadline).map_err(super::before_launch)?;
    let entry = match app_catalog::find(&entries, id) {
        Lookup::Found(entry) => entry,
        Lookup::Missing => return Err(super::before_launch(not_installed(id))),
        Lookup::Ambiguous(hits) => return Err(super::before_launch(ambiguous(id, &hits))),
    };
    match &entry.target {
        CatalogTarget::Packaged => {
            super::launch_packaged::launch_packaged(&entry.id, options, deadline, lease)
        }
        CatalogTarget::Program(program) => launch_program(program, options, deadline, lease),
    }
}

/// A separator makes `id` a path, except in the one id form the Apps folder
/// writes with one: a known folder's `{GUID}` followed by the program's path
/// inside it. Any other path, absolute or not, keeps the path rules and their
/// errors.
pub(super) fn handled_by_path(id: &str) -> bool {
    if id.trim().is_empty() || id.chars().any(char::is_control) {
        return true;
    }
    if id.contains(['\\', '/']) && !id.starts_with('{') {
        return true;
    }
    launch_identifier(id).is_ok_and(|normalized| {
        Path::new(&normalized).is_absolute() || resolve_executable(&normalized).is_ok()
    })
}

/// Starts a shortcut's program. Without shortcut arguments it is an ordinary
/// path launch, attaching to a running instance as any path launch does. A
/// shortcut that passes arguments always starts its program with them, since a
/// running instance of the same executable was started for something else.
fn launch_program(
    program: &ProgramTarget,
    options: &LaunchOptions,
    deadline: Deadline,
    lease: InteractionLease,
) -> Result<LaunchResult, AdapterError> {
    if !program.path.is_file() {
        return Err(super::before_launch(
            AdapterError::new(
                ErrorCode::AppNotFound,
                "The Start menu entry points at a program that is not on disk",
            )
            .with_details(serde_json::json!({ "path": program.path.to_string_lossy() })),
        ));
    }
    let mut merged = options.clone();
    if merged.cwd.is_none() {
        merged.cwd = program.path.parent().map(Path::to_path_buf);
    }
    let id = program.path.to_string_lossy().into_owned();
    let Some(arguments) = &program.arguments else {
        return super::launch_app_impl(&id, &merged, lease);
    };
    merged.args = app_catalog::split_arguments(arguments)
        .into_iter()
        .chain(options.args.iter().cloned())
        .collect();
    validate_launch_options(&merged).map_err(super::before_launch)?;
    let known_windows = super::launch_watch::window_ids(deadline);
    let (pid, token, started_ms) = super::create_process(&program.path, &merged, deadline)?;
    let target = super::Target {
        pid,
        process_instance: &token,
        started_ms,
        resident: known_windows.map(|known_windows| super::Resident {
            image: program.path.clone(),
            known_windows,
        }),
    };
    let sighting = super::observe_window(&target, &merged, deadline)?;
    drop(lease);
    Ok(super::spawned_result(&id, pid, token, sighting))
}

fn not_installed(id: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::AppNotFound,
        "No installed app or system program has this name",
    )
    .with_details(serde_json::json!({ "app_name": id }))
    .with_suggestion(
        "Run `agent-desktop list-apps --installed --app <part of the name>` and launch by a name or id it lists, or pass the program's full path.",
    )
}

fn ambiguous(id: &str, hits: &[&CatalogEntry]) -> AdapterError {
    let candidates: Vec<_> = hits
        .iter()
        .take(CANDIDATE_LIMIT)
        .map(|entry| serde_json::json!({ "name": entry.name, "id": entry.id }))
        .collect();
    AdapterError::new(
        ErrorCode::AmbiguousTarget,
        format!("{} installed apps match this name", hits.len()),
    )
    .with_details(serde_json::json!({ "app_name": id, "candidates": candidates }))
    .with_suggestion("Launch by one candidate's id.")
}

#[cfg(test)]
#[path = "launch_catalog_tests.rs"]
mod tests;
