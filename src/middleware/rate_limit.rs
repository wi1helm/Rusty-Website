use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Request, State},
    middleware::Next,
    response::Response,
    routing::MethodRouter,
};

use crate::{
    api::error::{ApiErrorCode, api_error, rate_limit_error},
    services::rate_limiter::{EndpointIpPolicy, RateLimiter},
};

/// A required IP policy attached when a public endpoint is registered.
#[derive(Clone)]
struct IpLimitState {
    limiter: Arc<RateLimiter>,
    policy: EndpointIpPolicy,
}

/// Adds a service-owned IP rate-limit policy to a route before handler extraction.
pub(crate) fn ip_limited<S>(route: MethodRouter<S>, limiter: Arc<RateLimiter>, policy: EndpointIpPolicy) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route.route_layer(axum::middleware::from_fn_with_state(IpLimitState { limiter, policy }, enforce_ip_limit))
}

/// Applies the route's IP policy before the request body is deserialized.
async fn enforce_ip_limit(State(state): State<IpLimitState>, request: Request, next: Next) -> Response {
    let Some(ConnectInfo(peer)) = request.extensions().get::<ConnectInfo<SocketAddr>>() else {
        tracing::error!("client socket address unavailable for public rate limiting");
        return api_error(axum::http::StatusCode::SERVICE_UNAVAILABLE, ApiErrorCode::ServiceUnavailable, "The service is temporarily unavailable. Please try again.");
    };

    let ip = state.limiter.client_ip(*peer, request.headers().get("x-forwarded-for"));
    if let Err(error) = state.limiter.check_endpoint_ip_request(state.policy, ip).await {
        return rate_limit_error(error);
    }

    next.run(request).await
}
