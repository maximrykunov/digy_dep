use anyhow::{Result, anyhow};
use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum_extra::extract::cookie::{Cookie, SameSite};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

const COOKIE_NAME: &str = "digy_session";

type HmacSha256 = Hmac<Sha256>;

pub fn hash_password(password: &str) -> Result<String> {
    let hash = Argon2::default()
        .hash_password(password.as_bytes())
        .map_err(|error| anyhow!("не удалось захэшировать пароль: {error}"))?;
    Ok(hash.to_string())
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn session_cookie(user_id: i64, secret: &str) -> Cookie<'static> {
    let value = sign_session(user_id, secret);
    Cookie::build((COOKIE_NAME, value))
        .http_only(true)
        .same_site(SameSite::Lax)
        .path("/")
        .build()
}

pub fn clear_session_cookie() -> Cookie<'static> {
    Cookie::build((COOKIE_NAME, ""))
        .http_only(true)
        .same_site(SameSite::Lax)
        .path("/")
        .removal()
        .build()
}

pub fn user_id_from_cookie(cookie_header: Option<&str>, secret: &str) -> Option<i64> {
    let header = cookie_header?;
    let prefix = format!("{COOKIE_NAME}=");
    let value = header.split(';').find_map(|part| {
        let part = part.trim();
        part.strip_prefix(&prefix)
    })?;
    verify_session(value, secret)
}

fn sign_session(user_id: i64, secret: &str) -> String {
    let payload = user_id.to_string();
    format!("{payload}.{}", hmac_hex(secret, &payload))
}

fn verify_session(value: &str, secret: &str) -> Option<i64> {
    let (payload, signature) = value.split_once('.')?;
    let expected = hmac_hex(secret, payload);
    if expected != signature {
        return None;
    }
    payload.parse().ok()
}

fn hmac_hex(secret: &str, payload: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC принимает ключ любой длины");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}
