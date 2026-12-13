//! Tools that change something. Read-only tokens are refused by the API itself.

use lar_mcp::Tool;
use serde_json::{Value, json};

use super::args::{Call, enc, text, with_query};

const APP: &str = "The app id, as list_apps shows it";

/// Schema of the argument a held change is repeated with.
const APPROVAL: &str = "Only when repeating a change that LarOS held for the owner's approval \
    (refusal code approval_pending): the id it gave, once the owner has allowed it";

/// The tools that act; each takes an optional `approval_id`.
pub fn tools() -> Vec<Tool> {
    let mut all = acting();
    all.extend(super::manage_tools::actions());
    all.into_iter().map(with_approval).collect()
}

fn with_approval(mut tool: Tool) -> Tool {
    if let Some(props) = tool
        .input_schema
        .get_mut("properties")
        .and_then(Value::as_object_mut)
    {
        props.insert(
            "approval_id".into(),
            json!({ "type": "integer", "description": APPROVAL }),
        );
    }
    tool
}

fn acting() -> Vec<Tool> {
    vec![
        Tool::new(
            "control_app",
            "Start, stop or restart an app",
            "Starts, stops or restarts an installed app's containers.",
            json!({
            "type": "object",
            "properties": { "app": { "type": "string", "description": APP },
                "action": { "type": "string", "enum": ["start", "stop", "restart"] } },
            "required": ["app", "action"] }),
            false,
            false,
        ),
        Tool::new(
            "install_app",
            "Install an app",
            "Installs a Store app with its default settings. Apps that ask for host-level permissions must be installed by the person in the Store.",
            json!({
            "type": "object", "properties": { "id": { "type": "string", "description": "The Store app id" } }, "required": ["id"] }),
            false,
            false,
        ),
        Tool::new(
            "update_app",
            "Update an app",
            "Updates an installed app to the newest version; LarOS rolls back if it fails.",
            json!({
            "type": "object", "properties": { "app": { "type": "string", "description": APP } }, "required": ["app"] }),
            false,
            false,
        ),
        Tool::new(
            "uninstall_app",
            "Uninstall an app",
            "Removes an app. Its data folder stays unless delete_data is true.",
            json!({
            "type": "object",
            "properties": { "app": { "type": "string", "description": APP },
                "delete_data": { "type": "boolean", "description": "Also delete the app's data (cannot be undone)" } },
            "required": ["app"] }),
            false,
            true,
        ),
        Tool::new(
            "create_folder",
            "Create a folder",
            "Creates a folder.",
            json!({
            "type": "object", "properties": { "path": { "type": "string", "description": "New folder path relative to the files root" } }, "required": ["path"] }),
            false,
            false,
        ),
        Tool::new(
            "move_to_trash",
            "Move to Trash",
            "Moves a file or folder to the Trash, where it can be restored.",
            json!({
            "type": "object", "properties": { "path": { "type": "string", "description": "Path relative to the files root" } }, "required": ["path"] }),
            false,
            false,
        ),
    ]
}

/// The REST call of acting tool `name`, or `None` when it is not one of these.
pub fn request(name: &str, args: &Value) -> Option<Result<Call, String>> {
    Some(match name {
        "control_app" => control(args),
        "install_app" => text(args, "id")
            .map(|id| Call::post("/api/v1/apps/install".into(), Some(json!({ "storeId": id })))),
        "update_app" => text(args, "app")
            .map(|app| Call::post(format!("/api/v1/apps/{}/update", enc(app)), Some(json!({})))),
        "uninstall_app" => text(args, "app").map(|app| {
            let delete = args.get("delete_data").and_then(Value::as_bool).unwrap_or(false);
            let uri = with_query(
                &format!("/api/v1/apps/{}", enc(app)),
                &[("deleteData", Some(delete.to_string()))],
            );
            Call::new("DELETE", uri, None)
        }),
        "create_folder" => text(args, "path")
            .map(|path| Call::post("/api/v1/files/mkdir".into(), Some(json!({ "path": path })))),
        "move_to_trash" => text(args, "path")
            .map(|path| Call::post("/api/v1/files/trash".into(), Some(json!({ "path": path })))),
        _ => return super::manage_tools::action(name, args),
    })
}

fn control(args: &Value) -> Result<Call, String> {
    let app = text(args, "app")?;
    let action = text(args, "action")?;
    if !matches!(action, "start" | "stop" | "restart") {
        return Err("action must be start, stop or restart".into());
    }
    Ok(Call::post(format!("/api/v1/apps/{}/{action}", enc(app)), None))
}
