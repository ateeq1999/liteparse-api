use laravel::prelude::*;

use crate::http::handlers::system;

pub fn routes(route: &mut Router) {
    route.get("/", system::index);

    route.fallback(async || laravel::abort(404));
}
