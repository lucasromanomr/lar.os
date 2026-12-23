//! Local eligibility can change while Cloudflare is checking a name.

use super::*;

#[tokio::test]
async fn save_rechecks_feature_state_installation_and_http_page_after_cloudflare() {
    for (change, code) in [
        ("disable", "app_address_feature_off"),
        ("uninstall", "not_found"),
        ("https", "app_address_no_http_page"),
    ] {
        let w = world();
        install(&w, "notes", Some(8080), WebScheme::Http);
        let app = active(&w).await;
        let pause = Arc::new(DnsPause::default());
        *w.api.6.lock().unwrap() = Some(pause.clone());
        let slow = edit(&app, "PUT", LABEL, Some(json!({"label":"tv"})));
        let interrupt = async {
            pause.entered.notified().await;
            match change {
                "disable" => {
                    let status = edit(&app, "DELETE", PATH, None).await.0;
                    assert_eq!(status, StatusCode::NO_CONTENT);
                }
                "uninstall" => w.apps.0.lock().unwrap().clear(),
                "https" => w.apps.0.lock().unwrap()[0].web_scheme = WebScheme::Https,
                _ => unreachable!(),
            }
            pause.resume.notify_one();
        };
        let (response, ()) = tokio::join!(slow, interrupt);
        assert_eq!(response.1["code"], code, "{change}");
    }
}
