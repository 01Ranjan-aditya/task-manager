//! Drop-in replacements for axum's `Json`, `Path` and `Query` extractors.
//!
//! They behave identically, except that a rejection (malformed JSON, wrong field type,
//! invalid UUID in the URL, ...) is converted into [`AppError`], so the client always gets
//! `{"error": "...", "message": "..."}` instead of axum's default plain-text body.

use axum::extract::{FromRequest, FromRequestParts};

use crate::error::AppError;

#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct ApiJson<T>(pub T);

#[derive(Debug, FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(AppError))]
pub struct ApiPath<T>(pub T);

#[derive(Debug, FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(AppError))]
pub struct ApiQuery<T>(pub T);
