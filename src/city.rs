//! Isi satu kota di memori. Tidak ada database. Daftar kota ada di hub.rs.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MAX_PLAYERS: usize = 50;
pub const NEAREST: usize = 10;
pub const STALE: Duration = Duration::from_secs(5);
pub const NAME_MAX: usize = 24;
pub const CHAT_MAX: usize = 120;
pub const CHAT_GAP: Duration = Duration::from_millis(800);
const MAP_LIMIT: f32 = 500.0;
const HEIGHT_MIN: f32 = -20.0;
const HEIGHT_MAX: f32 = 80.0;

#[derive(Clone, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub yaw: f32,
    pub jump: bool,
}

#[derive(Clone, Debug)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub pose: Pose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub id: String,
    pub name: String,
    pub text: String,
}

struct Player {
    name: String,
    guest_no: Option<u8>,
    pose: Pose,
    seen: Instant,
    last_chat: Option<Instant>,
}

#[derive(Default)]
pub struct City {
    players: HashMap<String, Player>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JoinError {
    Full,
}

impl City {
    pub fn join(&mut self, id: String, ticket_name: Option<String>, guest: bool, now: Instant) -> Result<String, JoinError> {
        self.drop_stale(now);
        if self.players.len() >= MAX_PLAYERS {
            return Err(JoinError::Full);
        }
        let (name, guest_no) = if guest {
            let no = self.free_guest_no();
            (format!("Tamu #{no}"), Some(no))
        } else {
            (clean_name(ticket_name), None)
        };
        self.players.insert(
            id,
            Player {
                name: name.clone(),
                guest_no,
                pose: Pose { x: 0.0, y: 0.0, h: 0.0, yaw: 0.0, jump: false },
                seen: now,
                last_chat: None,
            },
        );
        Ok(name)
    }

    pub fn leave(&mut self, id: &str) {
        self.players.remove(id);
    }

    pub fn pose(&mut self, id: &str, pose: Pose, now: Instant) -> bool {
        let Some(pose) = sanitize_pose(pose) else {
            return self.players.contains_key(id);
        };
        let Some(player) = self.players.get_mut(id) else {
            return false;
        };
        player.pose = pose;
        player.seen = now;
        true
    }

    /// Chat publik kota. Kosong, terlalu cepat, atau pemain hilang = ditolak.
    pub fn say(&mut self, id: &str, raw: &str, now: Instant) -> Option<ChatLine> {
        let text = sanitize_chat(raw)?;
        let player = self.players.get_mut(id)?;
        if player
            .last_chat
            .is_some_and(|prev| now.duration_since(prev) < CHAT_GAP)
        {
            return None;
        }
        player.last_chat = Some(now);
        player.seen = now;
        Some(ChatLine {
            id: id.to_string(),
            name: player.name.clone(),
            text,
        })
    }

    pub fn drop_stale(&mut self, now: Instant) -> Vec<String> {
        let stale: Vec<String> = self
            .players
            .iter()
            .filter(|(_, p)| now.duration_since(p.seen) > STALE)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale {
            self.players.remove(id);
        }
        stale
    }

    pub fn nearest(&self, id: &str) -> Vec<Peer> {
        let Some(me) = self.players.get(id) else {
            return Vec::new();
        };
        let mut others: Vec<Peer> = self
            .players
            .iter()
            .filter(|(other, _)| other.as_str() != id)
            .map(|(other, p)| Peer {
                id: other.clone(),
                name: p.name.clone(),
                pose: p.pose.clone(),
            })
            .collect();
        others.sort_by(|a, b| {
            let da = dist(me.pose.x, me.pose.y, a.pose.x, a.pose.y);
            let db = dist(me.pose.x, me.pose.y, b.pose.x, b.pose.y);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
        others.truncate(NEAREST);
        others
    }

    pub fn contains(&self, id: &str) -> bool {
        self.players.contains_key(id)
    }

    fn free_guest_no(&self) -> u8 {
        let used: Vec<u8> = self.players.values().filter_map(|p| p.guest_no).collect();
        (1..=MAX_PLAYERS as u8)
            .find(|n| !used.contains(n))
            .unwrap_or(1)
    }
}

fn dist(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

fn clean_name(raw: Option<String>) -> String {
    let cleaned: String = raw
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        "Pemain".into()
    } else {
        cleaned
    }
}

pub fn sanitize_chat(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(CHAT_MAX)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub fn sanitize_pose(pose: Pose) -> Option<Pose> {
    if ![pose.x, pose.y, pose.h, pose.yaw].iter().all(|v| v.is_finite()) {
        return None;
    }
    if pose.x.abs() > MAP_LIMIT || pose.y.abs() > MAP_LIMIT {
        return None;
    }
    if pose.h < HEIGHT_MIN || pose.h > HEIGHT_MAX {
        return None;
    }
    Some(pose)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose_at(x: f32, y: f32) -> Pose {
        Pose { x, y, h: 0.0, yaw: 0.0, jump: false }
    }

    #[test]
    fn tamu_dapat_nomor_terkecil() {
        let mut city = City::default();
        let now = Instant::now();
        assert_eq!(city.join("a".into(), None, true, now).unwrap(), "Tamu #1");
        assert_eq!(city.join("b".into(), None, true, now).unwrap(), "Tamu #2");
        city.leave("a");
        assert_eq!(city.join("c".into(), None, true, now).unwrap(), "Tamu #1");
    }

    #[test]
    fn nama_login_dari_tiket() {
        let mut city = City::default();
        let name = city
            .join("u".into(), Some("  Siti  ".into()), false, Instant::now())
            .unwrap();
        assert_eq!(name, "Siti");
        let long = city
            .join("v".into(), Some("Nama Yang Sangat Panjang Sekali".into()), false, Instant::now())
            .unwrap();
        assert_eq!(long.chars().count(), NAME_MAX);
        let blank = city
            .join("w".into(), Some("\n\t".into()), false, Instant::now())
            .unwrap();
        assert_eq!(blank, "Pemain");
    }

    #[test]
    fn chat_dibersihkan_dan_dibatasi() {
        assert_eq!(sanitize_chat("  halo   kota  ").as_deref(), Some("halo kota"));
        assert_eq!(sanitize_chat("\n\t").as_deref(), None);
        assert_eq!(sanitize_chat("").as_deref(), None);
        let long = "a".repeat(CHAT_MAX + 8);
        assert_eq!(sanitize_chat(&long).unwrap().chars().count(), CHAT_MAX);
    }

    #[test]
    fn chat_terlalu_cepat_ditolak() {
        let mut city = City::default();
        let now = Instant::now();
        city.join("me".into(), Some("Siti".into()), false, now).unwrap();
        let first = city.say("me", "hai", now).unwrap();
        assert_eq!(first.name, "Siti");
        assert_eq!(first.text, "hai");
        assert!(city.say("me", "lagi", now + Duration::from_millis(200)).is_none());
        assert!(city.say("me", "lagi", now + CHAT_GAP).is_some());
        assert!(city.say("hilang", "hai", now).is_none());
        assert!(city.say("me", "   ", now + CHAT_GAP + CHAT_GAP).is_none());
    }

    #[test]
    fn pose_tidak_wajar_ditolak() {
        assert!(sanitize_pose(Pose { x: f32::NAN, y: 0.0, h: 0.0, yaw: 0.0, jump: false }).is_none());
        assert!(sanitize_pose(Pose { x: 900.0, y: 0.0, h: 0.0, yaw: 0.0, jump: false }).is_none());
        assert!(sanitize_pose(Pose { x: 0.0, y: 0.0, h: 200.0, yaw: 0.0, jump: false }).is_none());
        assert!(sanitize_pose(pose_at(1.0, 2.0)).is_some());
        let mut city = City::default();
        let now = Instant::now();
        city.join("me".into(), Some("Aku".into()), false, now).unwrap();
        assert!(city.pose("me", Pose { x: f32::INFINITY, y: 0.0, h: 0.0, yaw: 0.0, jump: false }, now));
        assert!(city.nearest("lain").is_empty());
        assert!(city.contains("me"));
    }

    #[test]
    fn pemain_ke_51_ditolak() {
        let mut city = City::default();
        let now = Instant::now();
        for i in 0..MAX_PLAYERS {
            city.join(format!("p{i}"), None, true, now).unwrap();
        }
        assert_eq!(city.join("lebih".into(), None, true, now), Err(JoinError::Full));
        assert!(city.contains("p0"));
        assert!(!city.contains("lebih"));
    }

    #[test]
    fn hanya_sepuluh_terdekat() {
        let mut city = City::default();
        let now = Instant::now();
        city.join("me".into(), Some("Aku".into()), false, now).unwrap();
        city.pose("me", pose_at(0.0, 0.0), now);
        for i in 1..=12 {
            let id = format!("p{i}");
            city.join(id.clone(), Some(id.clone()), false, now).unwrap();
            city.pose(&id, pose_at(i as f32, 0.0), now);
        }
        let near = city.nearest("me");
        assert_eq!(near.len(), 10);
        assert_eq!(near[0].id, "p1");
        assert_eq!(near[9].id, "p10");
    }

    #[test]
    fn diam_lebih_dari_lima_detik_hilang() {
        let mut city = City::default();
        let start = Instant::now();
        city.join("a".into(), None, true, start).unwrap();
        let gone = city.drop_stale(start + Duration::from_secs(6));
        assert_eq!(gone, vec!["a".to_string()]);
        assert!(!city.contains("a"));
    }
}
