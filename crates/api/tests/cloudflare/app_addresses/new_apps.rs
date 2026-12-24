//! The install preference uses the same route protections as the address list.

use super::*;

#[tokio::test]
async fn install_preference_requires_activation_and_updates_without_remote_writes() {
    let w = world();
    let (app, _, _) = layers(&w, Role::Admin, false);
    let change = |enabled: bool| browser(Request::put(NEW_APPS), Some(json!({ "enabled": enabled })));
    let (status, body) = send_request(&app, change(false)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "app_address_feature_off");

    published(&app).await;
    let enable = |auto_new_apps| {
        let mut body = json!({ "hostname": LAR, "confirmExposure": true });
        if let Some(enabled) = auto_new_apps {
            body["autoNewApps"] = json!(enabled);
        }
        request("PUT", Some(body))
    };
    for (choice, expected) in [(None, true), (Some(false), false)] {
        assert_eq!(send_request(&app, enable(choice)).await.0, StatusCode::NO_CONTENT);
        let settings = send_request(&app, request("GET", None)).await.1;
        assert_eq!(settings["autoNewApps"], expected);

        let before = w.api.0.lock().unwrap().clone();
        assert_eq!(
            send_request(&app, change(!expected)).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(*w.api.0.lock().unwrap(), before);
        let settings = send_request(&app, request("GET", None)).await.1;
        assert_eq!(settings["autoNewApps"], !expected);
        assert_eq!(settings["enabled"], true);
        assert_eq!(settings["chosen"], LAR);
        assert_eq!(
            send_request(&app, request("DELETE", None)).await.0,
            StatusCode::NO_CONTENT
        );
    }
}
