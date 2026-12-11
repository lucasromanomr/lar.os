use std::net::SocketAddr;

use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::{self, Next};
use axum::response::Response;
use lar_application::activity::RecordChange;
use lar_domain::activity::NewChange;
use lar_domain::auth::User;

use super::ActivityState;

/// Records every successful write made by a signed-in user. Goes inside `protect`, so the
/// session check has already put the `User` in the request.
pub fn record_changes(routes: Router, state: ActivityState) -> Router {
    routes.route_layer(middleware::from_fn_with_state(state, record))
}

async fn record(State(state): State<ActivityState>, req: Request, next: Next) -> Response {
    let method = req.method().as_str().to_owned();
    let path = req.uri().path().to_owned();
    if !RecordChange::wants(&method, &path) {
        return next.run(req).await;
    }
    let user = req
        .extensions()
        .get::<User>()
        .map(|u| u.username.as_str().to_owned());
    // shortcut: the TCP peer, like the session list; behind a tunnel it is the local address.
    let address = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(a)| a.ip().to_string());
    let response = next.run(req).await;
    if let Some(user) = user
        && response.status().is_success()
    {
        let change = NewChange::new(&user, &method, &path, response.status().as_u16(), address);
        // Own task: the answer is not held up, and a client that hangs up cannot drop the record.
        let record = state.record;
        tokio::spawn(async move { record.execute(change).await });
    }
    response
}
