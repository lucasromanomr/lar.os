//! App diagnostics, backup management and file editing through their existing API routes.

use lar_mcp::Tool;
use serde_json::{Value, json};

use super::args::{Call, Payload, Reply, enc, id, path_query, text, with_query};
use super::read_tools::{APP, none, one};

pub(super) const TEXT_LIMIT: usize = 48 * 1024;
const PATH: &str = "A path relative to the Files root";
const PLAN: &str = "The backup plan id from get_backup_status";

pub(super) fn reads() -> Vec<Tool> {
    let read = |name, title, about, schema| Tool::new(name, title, about, schema, true, false);
    vec![
        read(
            "get_app_details",
            "Installed app details",
            "Live state, version, containers, address fields and source for one installed app. Use source.storeId with get_store_app to learn what a Store app does.",
            one("app", APP),
        ),
        read(
            "plan_app_install",
            "Plan an installation",
            "Check a Store app's architecture support, ports, conflicts and requested permissions.",
            one("id", "The Store app id"),
        ),
        read(
            "get_app_versions",
            "App versions",
            "Inspect running image versions, tags and available updates.",
            one("app", APP),
        ),
        read(
            "get_app_dependencies",
            "App dependencies",
            "List the apps this app depends on and their status.",
            one("app", APP),
        ),
        read(
            "get_app_settings",
            "App settings",
            "Inspect resource limits, restart policy, ports, image tags, data mounts and Compose defaults. Environment overrides and custom labels are omitted.",
            one("app", APP),
        ),
        read(
            "get_app_compose",
            "Read app Compose",
            "Read the installed app's Compose YAML and whether it was edited. May contain credentials.",
            one("app", APP),
        ),
        read(
            "get_app_data_location",
            "App data location",
            "Locate managed app data in Files. Null means the default location.",
            one("app", APP),
        ),
        read(
            "get_app_job_log",
            "App job log",
            "Read the result and logs for a job returned by list_app_jobs or an app change.",
            numeric("job_id", "The job id"),
        ),
        read(
            "get_file_info",
            "File or folder information",
            "Inspect file counts, size and which installed apps mount this path.",
            one("path", PATH),
        ),
        read(
            "read_text_file",
            "Read a text file",
            "Read exact UTF-8 text (up to 48 KiB) and its modified timestamp for save_text_file. May contain credentials.",
            one("path", PATH),
        ),
        read(
            "list_trash",
            "List the Trash",
            "See restorable items and their ids.",
            none(),
        ),
        read(
            "get_backup_status",
            "Backup status",
            "List backup plans and their latest activity.",
            none(),
        ),
        read(
            "list_backup_runs",
            "Backup run history",
            "Check the results of recent runs.",
            numeric("plan_id", PLAN),
        ),
        read(
            "list_backup_snapshots",
            "Backup snapshots",
            "List available snapshots for a backup plan.",
            numeric("plan_id", PLAN),
        ),
        read(
            "get_system_update",
            "System update status",
            "Read the running version, update channel and available LarOS release.",
            none(),
        ),
        read(
            "get_system_update_progress",
            "System update progress",
            "Read the last install attempt and its log.",
            none(),
        ),
    ]
}

pub(super) fn actions() -> Vec<Tool> {
    let act = |name, title, about, schema| Tool::new(name, title, about, schema, false, true);
    vec![
        act(
            "update_app_settings",
            "Change app settings",
            "Patch runtime and appearance settings. Only supplied fields change. Container changes run as a job and roll back on failure.",
            json!({"type":"object","required":["app","settings"],"properties":{
                "app":{"type":"string","description":APP},
                "settings":{"type":"object","additionalProperties":false,"properties":{
                    "autoUpdate":{"type":"boolean"},
                    "restart":{"enum":["file","no","always","unless-stopped","on-failure"]},
                    "memoryMib":{"type":"integer","minimum":0,"description":"0 uses the Compose default"},
                    "network":{"enum":["default","host","shared"]},
                    "gpu":{"enum":["none","auto"]},
                    "imagePolicy":{"enum":["follow","pinned"]},
                    "displayName":{"type":["string","null"]},
                    "openInWindow":{"type":"boolean"},
                    "imageTags":{"type":"array","description":"Replaces all image tag overrides","items":{
                        "type":"object","required":["service","tag"],"properties":{"service":{"type":"string"},"tag":{"type":"string"}}
                    }}
                }}
            }}),
        ),
        Tool::new(
            "check_app_compose",
            "Validate app Compose",
            "Check YAML and report requested permissions without saving. Requires a token that can act because the API accepts the YAML in a POST.",
            strings(&[("app", APP), ("yaml", "Proposed Compose file")]),
            true,
            false,
        ),
        act(
            "save_app_compose",
            "Save app Compose",
            "Replace an installed app's Compose file and apply it as a job. Validate it first and show requested permissions. A failing start restores the previous file.",
            strings(&[("app", APP), ("yaml", "Validated Compose file")]),
        ),
        act(
            "reset_app_compose",
            "Restore original Compose",
            "Return to the Compose file the app shipped with.",
            one("app", APP),
        ),
        act(
            "rollback_app",
            "Roll back app update",
            "Return to the version before the last app update.",
            one("app", APP),
        ),
        act(
            "repair_app_permissions",
            "Repair app permissions",
            "Restore ownership of an app's data folders for its container user.",
            one("app", APP),
        ),
        act(
            "rename_file",
            "Rename an item",
            "Rename a file or folder in its current folder.",
            strings(&[
                ("path", PATH),
                ("new_name", "One name, with no directory separators"),
            ]),
        ),
        act(
            "move_file",
            "Move an item",
            "Move without replacing an existing file.",
            strings(&[
                ("path", PATH),
                ("to_dir", "Destination folder; an empty string is the Files root"),
            ]),
        ),
        Tool::new(
            "copy_file",
            "Copy an item",
            "Copy, choosing a new name if the name is taken.",
            strings(&[
                ("path", PATH),
                ("to_dir", "Destination folder; an empty string is the Files root"),
            ]),
            false,
            false,
        ),
        act(
            "set_file_tags",
            "Set file tags",
            "Replace an item's tags. An empty list clears them.",
            json!({"type":"object","required":["path","tags"],"properties":{
                "path":{"type":"string","description":PATH},"tags":{"type":"array","items":{"type":"string"}}
            }}),
        ),
        act(
            "save_text_file",
            "Save a text file",
            "Create a UTF-8 file or update the version read by read_text_file. Limit 48 KiB.",
            json!({"type":"object","required":["path","text"],"properties":{
                "path":{"type":"string","description":PATH},"text":{"type":"string"},
                "expected_modified":{"type":"string","description":"The modified timestamp from read_text_file. Omit only to create."}
            }}),
        ),
        Tool::new(
            "restore_from_trash",
            "Restore from Trash",
            "Restore an item to its original location.",
            numeric("id", "The id from list_trash"),
            false,
            false,
        ),
        Tool::new(
            "run_backup",
            "Run backup now",
            "Start a backup using an existing plan.",
            numeric("plan_id", PLAN),
            false,
            false,
        ),
    ]
}

pub(super) fn read(name: &str, args: &Value) -> Option<Result<Call, String>> {
    let get = |path: &str| Ok(Call::get(path.to_owned()));
    let app = |suffix| app_path(args, suffix).map(Call::get);
    Some(match name {
        "get_app_details" => text(args, "app")
            .map(|app| Call::get(with_query("/api/v1/apps", &[("id", Some(app.to_owned()))]))),
        "plan_app_install" => text(args, "id").map(|id| {
            Call::get(with_query(
                "/api/v1/apps/plan",
                &[("storeId", Some(id.to_owned()))],
            ))
        }),
        "get_app_versions" => app("versions"),
        "get_app_dependencies" => app("dependencies"),
        "get_app_settings" => app("settings").map(|call| call.replying(Reply::AppSettings)),
        "get_app_compose" => app("compose"),
        "get_app_data_location" => app("data-location"),
        "get_app_job_log" => id(args, "job_id").map(|id| Call::get(format!("/api/v1/apps/jobs/{id}/log"))),
        "get_file_info" => string(args, "path").map(|path| Call::get(path_query("/api/v1/files/info", path))),
        "read_text_file" => text(args, "path")
            .map(|path| Call::get(path_query("/api/v1/files/download", path)).replying(Reply::TextFile)),
        "list_trash" => get("/api/v1/files/trash"),
        "get_backup_status" => get("/api/v1/backups"),
        "list_backup_runs" => backup_path(args, "runs").map(Call::get),
        "list_backup_snapshots" => backup_path(args, "snapshots").map(Call::get),
        "get_system_update" => get("/api/v1/updates"),
        "get_system_update_progress" => get("/api/v1/updates/progress"),
        _ => return None,
    })
}

pub(super) fn action(name: &str, args: &Value) -> Option<Result<Call, String>> {
    let app = |suffix| app_path(args, suffix).map(|path| Call::post(path, None));
    Some(match name {
        "update_app_settings" => update_settings(args),
        "check_app_compose" | "save_app_compose" => {
            let check = name == "check_app_compose";
            let suffix = if check { "compose/check" } else { "compose" };
            app_path(args, suffix).and_then(|uri| {
                let yaml = text(args, "yaml")?;
                Ok(json_call(
                    if check { "POST" } else { "PUT" },
                    uri,
                    json!({"yaml":yaml}),
                ))
            })
        }
        "reset_app_compose" => app_path(args, "compose").map(|uri| Call::new("DELETE", uri, None)),
        "rollback_app" => app("rollback"),
        "repair_app_permissions" => app("repair-permissions"),
        "rename_file" => text(args, "path").and_then(|path| {
            let name = text(args, "new_name")?;
            Ok(Call::post(
                "/api/v1/files/rename".into(),
                Some(json!({"path":path,"newName":name})),
            ))
        }),
        "move_file" | "copy_file" => text(args, "path").and_then(|from| {
            let target = string(args, "to_dir")?;
            let route = if name == "move_file" {
                "/api/v1/files/move"
            } else {
                "/api/v1/files/copy"
            };
            Ok(Call::post(
                route.into(),
                Some(json!({"from":from,"toDir":target})),
            ))
        }),
        "set_file_tags" => text(args, "path").and_then(|path| {
            let tags = args
                .get("tags")
                .filter(|value| {
                    value
                        .as_array()
                        .is_some_and(|tags| tags.iter().all(Value::is_string))
                })
                .ok_or("tags must be a list of strings")?;
            Ok(json_call(
                "PUT",
                "/api/v1/files/tags".into(),
                json!({"path":path,"tags":tags}),
            ))
        }),
        "save_text_file" => save_text(args),
        "restore_from_trash" => {
            id(args, "id").map(|id| Call::post(format!("/api/v1/files/trash/{id}/restore"), None))
        }
        "run_backup" => backup_path(args, "run").map(|uri| Call::post(uri, None)),
        _ => return None,
    })
}

fn app_path(args: &Value, suffix: &str) -> Result<String, String> {
    Ok(format!("/api/v1/apps/{}/{}", enc(text(args, "app")?), suffix))
}

fn backup_path(args: &Value, suffix: &str) -> Result<String, String> {
    Ok(format!(
        "/api/v1/backups/plans/{}/{}",
        id(args, "plan_id")?,
        suffix
    ))
}

fn json_call(method: &'static str, uri: String, body: Value) -> Call {
    Call::new(method, uri, Some(Payload::Json(body)))
}

/// Unlike `text`, accepts empty text, including an empty file or the Files root.
fn string<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("argument `{name}` must be a string"))
}

fn save_text(args: &Value) -> Result<Call, String> {
    let path = text(args, "path")?;
    let content = string(args, "text")?;
    if content.len() > TEXT_LIMIT || content.contains('\0') {
        return Err("provide UTF-8 text without NUL bytes and no larger than 48 KiB".into());
    }
    let expected = args
        .get("expected_modified")
        .map(|_| text(args, "expected_modified"))
        .transpose()?;
    if let Some(value) = expected {
        use time::format_description::well_known::Rfc3339;
        time::OffsetDateTime::parse(value, &Rfc3339)
            .map_err(|_| "expected_modified must be an RFC 3339 timestamp")?;
    }
    let uri = with_query(
        "/api/v1/files/text",
        &[
            ("path", Some(path.to_owned())),
            ("expected", expected.map(str::to_owned)),
        ],
    );
    Ok(Call::new("PUT", uri, Some(Payload::Text(content.to_owned()))))
}

fn update_settings(args: &Value) -> Result<Call, String> {
    let uri = app_path(args, "settings")?;
    let settings = args
        .get("settings")
        .and_then(Value::as_object)
        .ok_or("settings must be an object")?;
    if settings.is_empty() {
        return Err("provide at least one app setting".into());
    }
    for key in settings.keys() {
        if !matches!(
            key.as_str(),
            "autoUpdate"
                | "restart"
                | "memoryMib"
                | "network"
                | "gpu"
                | "imagePolicy"
                | "displayName"
                | "openInWindow"
                | "imageTags"
        ) {
            return Err(format!("unsupported app setting: {key}"));
        }
    }
    let body = Value::Object(settings.clone());
    serde_json::from_value::<crate::apps::AppSettingsPatch>(body.clone())
        .map_err(|error| format!("invalid app settings: {error}"))?;
    Ok(json_call("PATCH", uri, body).replying(Reply::AppSettings))
}

fn numeric(name: &str, description: &str) -> Value {
    json!({"type":"object","required":[name],"properties":{
        (name):{"type":"integer","minimum":1,"description":description}
    }})
}

fn strings(fields: &[(&str, &str)]) -> Value {
    let properties = fields
        .iter()
        .map(|(name, description)| {
            (
                (*name).to_owned(),
                json!({"type":"string","description":description}),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let required: Vec<_> = fields.iter().map(|(name, _)| name).collect();
    json!({"type":"object","properties":properties,"required":required})
}
