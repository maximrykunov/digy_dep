use axum::http::header;
use axum::response::IntoResponse;

pub(super) async fn admin_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../static/admin.css"),
    )
}

pub(super) async fn font_latin() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-latin-wght-normal.woff2").as_slice(),
    )
}

pub(super) async fn font_latin_ext() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-latin-ext-wght-normal.woff2").as_slice(),
    )
}

pub(super) async fn font_cyrillic() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "font/woff2")],
        include_bytes!("../../static/fonts/geist-cyrillic-wght-normal.woff2").as_slice(),
    )
}
