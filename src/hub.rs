//! Status relay di memori: ruang per kota, tiket sekali pakai, batas soket.
//! Transport WebSocket tidak masuk ke sini.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{broadcast, Mutex};

use crate::city::{ChatLine, City, Peer, Pose, MAX_PLAYERS};
use crate::ticket::{self, Verifier};

/// Kota kalau `CITIES` kosong.
const DEFAULT_CITY: &str = "sambas";
/// Soket di luar pemain aktif: yang sedang masuk, dan yang ditolak karena penuh.
const SPARE_SOCKETS: usize = 30;
const JTI_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, PartialEq, Eq)]
pub enum AdmitError {
    Bad,
    Full,
}

/// Satu kota: pemain dan chat-nya tidak terlihat dari kota lain.
pub struct Room {
    city: Mutex<City>,
    chat: broadcast::Sender<ChatLine>,
}

/// Tempat pemain di satu kota. Pindah kota = sambungan baru dengan tiket baru.
pub struct Seat {
    pub room: Arc<Room>,
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

struct Inner {
    rooms: HashMap<String, Arc<Room>>,
    /// Untuk aplikasi lama yang tidak mengirim kota.
    default_city: String,
    verifier: Option<Verifier>,
    next_id: AtomicU64,
    used_jti: Mutex<HashMap<String, Instant>>,
    sockets: AtomicUsize,
}

impl Room {
    fn new() -> Self {
        let (chat, _) = broadcast::channel(64);
        Self { city: Mutex::new(City::default()), chat }
    }

    pub fn subscribe_chat(&self) -> broadcast::Receiver<ChatLine> {
        self.chat.subscribe()
    }

    pub async fn pose(&self, id: &str, pose: Pose, now: Instant) -> bool {
        self.city.lock().await.pose(id, pose, now)
    }

    pub async fn say(&self, id: &str, text: &str, now: Instant) -> bool {
        let mut city = self.city.lock().await;
        let Some(line) = city.say(id, text, now) else {
            return city.contains(id);
        };
        let _ = self.chat.send(line);
        true
    }

    pub async fn nearest(&self, id: &str) -> Option<Vec<Peer>> {
        let city = self.city.lock().await;
        if !city.contains(id) {
            return None;
        }
        Some(city.nearest(id))
    }

    pub async fn leave(&self, id: &str) {
        self.city.lock().await.leave(id);
    }
}

impl Hub {
    /// `cities` = daftar id dipisah koma. Yang pertama jadi kota default.
    pub fn new(public_pem: String, cities: &str) -> Self {
        let mut ids: Vec<&str> = cities.split(',').map(str::trim).filter(|id| !id.is_empty()).collect();
        if ids.is_empty() {
            ids.push(DEFAULT_CITY);
        }
        Self {
            inner: Arc::new(Inner {
                default_city: ids[0].to_string(),
                rooms: ids.iter().map(|id| (id.to_string(), Arc::new(Room::new()))).collect(),
                verifier: Verifier::from_pem(&public_pem).ok(),
                next_id: AtomicU64::new(1),
                used_jti: Mutex::new(HashMap::new()),
                sockets: AtomicUsize::new(0),
            }),
        }
    }

    pub fn sockets_full(&self) -> bool {
        let max = self.inner.rooms.len() * MAX_PLAYERS + SPARE_SOCKETS;
        self.inner.sockets.load(Ordering::Relaxed) >= max
    }

    pub fn open_socket(&self) {
        self.inner.sockets.fetch_add(1, Ordering::Relaxed);
    }

    pub fn close_socket(&self) {
        self.inner.sockets.fetch_sub(1, Ordering::Relaxed);
    }

    pub async fn admit(&self, token: &str, city: Option<&str>, now: Instant) -> Result<Seat, AdmitError> {
        let Some(verifier) = self.inner.verifier.as_ref() else {
            return Err(AdmitError::Bad);
        };
        let claims = verifier.verify(token).map_err(|_| AdmitError::Bad)?;
        // Hanya kota terdaftar: pemain tidak bisa membuat ruang sembarangan.
        let room = self
            .inner
            .rooms
            .get(city.unwrap_or(&self.inner.default_city))
            .ok_or(AdmitError::Bad)?
            .clone();
        {
            let mut used = self.inner.used_jti.lock().await;
            if used.get(&claims.jti).is_some_and(|until| *until > now) {
                return Err(AdmitError::Bad);
            }
            used.insert(claims.jti, now + JTI_TTL);
        }
        let id = format!("p{}", self.inner.next_id.fetch_add(1, Ordering::Relaxed));
        let name = room
            .city
            .lock()
            .await
            .join(id.clone(), claims.name, claims.guest, now)
            .map_err(|_| AdmitError::Full)?;
        Ok(Seat { room, id, name })
    }

    pub async fn sweep(&self, now: Instant) {
        for room in self.inner.rooms.values() {
            room.city.lock().await.drop_stale(now);
        }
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
        let hub = Hub::new(PUBLIC.into(), "");
        let now = Instant::now();
        let first = hub.admit(&token("jti-a"), None, now).await.unwrap();
        assert_eq!(first.name, "Siti");
        assert_eq!(hub.admit(&token("jti-a"), None, now).await.err(), Some(AdmitError::Bad));
        assert!(hub.admit(&token("jti-b"), None, now).await.is_ok());
    }

    #[tokio::test]
    async fn tanpa_kunci_semua_tiket_ditolak() {
        let hub = Hub::new(String::new(), "");
        assert_eq!(hub.admit("apa-saja", None, Instant::now()).await.err(), Some(AdmitError::Bad));
    }

    #[tokio::test]
    async fn chat_kota_disebar_tanpa_database() {
        let hub = Hub::new(PUBLIC.into(), "");
        let now = Instant::now();
        let Seat { room, id, .. } = hub.admit(&token("jti-chat"), None, now).await.unwrap();
        let mut rx = room.subscribe_chat();
        assert!(room.say(&id, "  hai kota ", now).await);
        let line = rx.recv().await.unwrap();
        assert_eq!(line.text, "hai kota");
        assert_eq!(line.name, "Siti");
        assert!(room.say(&id, "lagi", now).await);
        assert!(rx.try_recv().is_err());
        assert!(!room.say("hilang", "hai", now).await);
    }

    #[tokio::test]
    async fn pemain_dan_chat_tidak_bocor_antar_kota() {
        let hub = Hub::new(PUBLIC.into(), "sambas, singkawang");
        let now = Instant::now();
        let a = hub.admit(&token("a"), Some("sambas"), now).await.unwrap();
        let b = hub.admit(&token("b"), Some("singkawang"), now).await.unwrap();
        // Aplikasi lama tidak mengirim kota: masuk kota pertama.
        let old = hub.admit(&token("c"), None, now).await.unwrap();

        let seen = a.room.nearest(&a.id).await.unwrap();
        assert_eq!(seen.iter().map(|p| p.id.clone()).collect::<Vec<_>>(), vec![old.id]);
        assert!(b.room.nearest(&b.id).await.unwrap().is_empty());

        let mut in_a = a.room.subscribe_chat();
        let mut in_b = b.room.subscribe_chat();
        assert!(b.room.say(&b.id, "hai", now).await);
        assert_eq!(in_b.try_recv().unwrap().text, "hai");
        assert!(in_a.try_recv().is_err());
    }

    #[tokio::test]
    async fn kota_penuh_tidak_menutup_kota_lain() {
        let hub = Hub::new(PUBLIC.into(), "sambas,singkawang");
        let now = Instant::now();
        for i in 0..MAX_PLAYERS {
            assert!(hub.admit(&token(&format!("s{i}")), Some("sambas"), now).await.is_ok());
        }
        assert_eq!(hub.admit(&token("lebih"), Some("sambas"), now).await.err(), Some(AdmitError::Full));
        assert!(hub.admit(&token("lain"), Some("singkawang"), now).await.is_ok());
    }

    #[tokio::test]
    async fn kota_tak_terdaftar_ditolak_tanpa_menghabiskan_tiket() {
        let hub = Hub::new(PUBLIC.into(), "sambas");
        let now = Instant::now();
        assert_eq!(hub.admit(&token("x"), Some("atlantis"), now).await.err(), Some(AdmitError::Bad));
        assert!(hub.admit(&token("x"), Some("sambas"), now).await.is_ok());
    }

    #[tokio::test]
    async fn sapuan_membersihkan_semua_kota() {
        let hub = Hub::new(PUBLIC.into(), "sambas,singkawang");
        let now = Instant::now();
        let a = hub.admit(&token("a"), Some("sambas"), now).await.unwrap();
        let b = hub.admit(&token("b"), Some("singkawang"), now).await.unwrap();
        hub.sweep(now + Duration::from_secs(6)).await;
        assert!(a.room.nearest(&a.id).await.is_none());
        assert!(b.room.nearest(&b.id).await.is_none());
    }

    #[test]
    fn batas_soket_mengikuti_jumlah_kota() {
        for (cities, limit) in [("", 80), ("sambas", 80), ("sambas,singkawang", 130)] {
            let hub = Hub::new(String::new(), cities);
            for _ in 0..limit - 1 {
                hub.open_socket();
            }
            assert!(!hub.sockets_full(), "{cities}");
            hub.open_socket();
            assert!(hub.sockets_full(), "{cities}");
        }
    }
}
