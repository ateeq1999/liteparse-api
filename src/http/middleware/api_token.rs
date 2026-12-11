use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};

use crate::config::liteparse_api::LiteparseApi;

#[middleware]
pub async fn authenticate_api(
    settings: Section<LiteparseApi>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(expected) = settings.api_token.as_deref().filter(|token| !token.is_empty()) {
        let provided = request
            .header("authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .or_else(|| request.header("x-api-key"));

        if provided != Some(expected) {
            laravel::abort!(401, "Invalid or missing API token.");
        }
    }

    Ok(next.run(request).await)
}
