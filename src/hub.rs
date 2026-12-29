//! Status kota di memori: pemain, tiket sekali pakai, batas soket.
//! Transport WebSocket tidak masuk ke sini.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use crate::city::{City, Peer, Pose};
use crate::ticket::{self, Verifier};

pub const MAX_SOCKETS: usize = 80;
const JTI_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq, Eq)]
pub enum AdmitError {
    Bad,
    Full,
}

#[derive(Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

struct Inner {
    city: Mutex<City>,
    verifier: Option<Verifier>,
    next_id: AtomicU64,
    used_jti: Mutex<HashMap<String, Instant>>,
    sockets: AtomicUsize,
}

impl Hub {
    pub fn new(public_pem: String) -> Self {
        Self {
            inner: Arc::new(Inner {
                city: Mutex::new(City::default()),
                verifier: Verifier::from_pem(&public_pem).ok(),
                next_id: AtomicU64::new(1),
                used_jti: Mutex::new(HashMap::new()),
                sockets: AtomicUsize::new(0),
            }),
        }
    }

    pub fn sockets_full(&self) -> bool {
        self.inner.sockets.load(Ordering::Relaxed) >= MAX_SOCKETS
    }

    pub fn open_socket(&self) {
        self.inner.sockets.fetch_add(1, Ordering::Relaxed);
    }

    pub fn close_socket(&self) {
        self.inner.sockets.fetch_sub(1, Ordering::Relaxed);
    }

    pub async fn admit(&self, token: &str, now: Instant) -> Result<(String, String), AdmitError> {
        let Some(verifier) = self.inner.verifier.as_ref() else {
            return Err(AdmitError::Bad);
        };
        let claims = verifier.verify(token).map_err(|_| AdmitError::Bad)?;
        {
            let mut used = self.inner.used_jti.lock().await;
            if used.get(&claims.jti).is_some_and(|until| *until > now) {
                return Err(AdmitError::Bad);
            }
            used.insert(claims.jti, now + JTI_TTL);
        }
        let id = format!("p{}", self.inner.next_id.fetch_add(1, Ordering::Relaxed));
        let mut city = self.inner.city.lock().await;
        match city.join(id.clone(), claims.name, claims.guest, now) {
            Ok(name) => Ok((id, name)),
            Err(_) => Err(AdmitError::Full),
        }
    }

    pub async fn pose(&self, id: &str, pose: Pose, now: Instant) -> bool {
        self.inner.city.lock().await.pose(id, pose, now)
    }

    pub async fn nearest(&self, id: &str) -> Option<Vec<Peer>> {
        let city = self.inner.city.lock().await;
        if !city.contains(id) {
            return None;
        }
        Some(city.nearest(id))
    }

    pub async fn leave(&self, id: &str) {
        self.inner.city.lock().await.leave(id);
    }

    pub async fn sweep(&self, now: Instant) {
        self.inner.city.lock().await.drop_stale(now);
        self.inner.used_jti.lock().await.retain(|_, until| *until > now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
    use serde::Serialize;

    const PRIVATE: &str = include_str!("../tests/ticket-test.key");
    const PUBLIC: &str = include_str!("../tests/ticket-test.pub");

    #[derive(Serialize)]
    struct Claims {
        sub: String,
        jti: String,
        name: String,
        guest: bool,
        aud: String,
        exp: usize,
    }

    fn token(jti: &str) -> String {
        encode(
            &Header::new(Algorithm::RS256),
            &Claims {
                sub: "u1".into(),
                jti: jti.into(),
                name: "Siti".into(),
                guest: false,
                aud: ticket::AUDIENCE.into(),
                exp: 4_102_444_800,
            },
            &EncodingKey::from_rsa_pem(PRIVATE.as_bytes()).unwrap(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn tiket_sekali_pakai() {
        let hub = Hub::new(PUBLIC.into());
        let now = Instant::now();
        let first = hub.admit(&token("jti-a"), now).await.unwrap();
        assert_eq!(first.1, "Siti");
        assert_eq!(hub.admit(&token("jti-a"), now).await, Err(AdmitError::Bad));
        assert!(hub.admit(&token("jti-b"), now).await.is_ok());
    }

    #[tokio::test]
    async fn tanpa_kunci_semua_tiket_ditolak() {
        let hub = Hub::new(String::new());
        assert_eq!(hub.admit("apa-saja", Instant::now()).await, Err(AdmitError::Bad));
    }
}
