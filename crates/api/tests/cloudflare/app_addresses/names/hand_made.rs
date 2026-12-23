//! Cloudflare names supplement the LarOS address regardless of its state.

use super::*;

#[tokio::test]
async fn direct_names_stay_in_order_beside_an_active_off_or_https_only_address() {
    let w = world();
    install(&w, "notes", Some(8080), WebScheme::Http);
    install(&w, "tls", Some(4443), WebScheme::Https);
    let app = active(&w).await;
    let mut tls = rule("secure", 4443, 3);
    tls.service = "https://192.168.0.2:4443".into();
    *w.api.1.lock().unwrap() = vec![
        rule("watch", 8080, 0),
        rule("movies", 8080, 1),
        rule("watch", 8080, 2),
        tls,
    ];
    let get = || send_request(&app, request("GET", None));
    let list = get().await.1;
    let notes = row(&list, "notes");
    assert_eq!(notes["state"], "active");
    assert_eq!(notes["hostname"], "notes-lar.example.com");
    assert_eq!(
        notes["handMadeHostnames"],
        json!(["watch.example.com", "movies.example.com"])
    );
    let tls = row(&list, "tls");
    assert_eq!(tls["state"], "httpsOnly");
    assert_eq!(tls["hostname"], Value::Null);
    assert_eq!(tls["handMadeHostnames"], json!(["secure.example.com"]));

    assert_eq!(
        edit(&app, "PUT", ENABLED, Some(json!({"enabled":false}))).await.0,
        StatusCode::NO_CONTENT
    );
    let off = get().await.1;
    assert_eq!(row(&off, "notes")["state"], "off");
    assert_eq!(row(&off, "notes")["reason"], "disabled");
    assert_eq!(row(&off, "notes")["hostname"], Value::Null);
    assert_eq!(
        row(&off, "notes")["handMadeHostnames"],
        notes["handMadeHostnames"]
    );

    w.api.5.store(true, Ordering::Relaxed);
    let unchecked = get().await.1;
    assert_eq!(unchecked["handMadeKnown"], false);
    assert_eq!(row(&unchecked, "notes")["handMadeHostnames"], json!([]));
    assert_eq!(row(&unchecked, "tls")["state"], "httpsOnly");
}
