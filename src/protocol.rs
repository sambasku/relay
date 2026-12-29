//! Bentuk pesan kabel. Satu tempat untuk nama field dan kode balasan.

use serde::Deserialize;
use serde_json::json;

use crate::city::Peer;

#[derive(Deserialize)]
pub struct Hello {
    pub t: String,
    pub ticket: String,
}

#[derive(Deserialize)]
pub struct PoseMsg {
    pub t: String,
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub yaw: f32,
    pub jump: bool,
}

pub fn bad() -> String {
    json!({"t": "bad"}).to_string()
}

pub fn full() -> String {
    json!({"t": "full"}).to_string()
}

pub fn welcome(id: &str, name: &str) -> String {
    json!({"t": "welcome", "id": id, "name": name}).to_string()
}

pub fn near(peers: &[Peer]) -> String {
    json!({
        "t": "near",
        "peers": peers.iter().map(|p| json!({
            "id": p.id,
            "name": p.name,
            "x": p.pose.x,
            "y": p.pose.y,
            "h": p.pose.h,
            "yaw": p.pose.yaw,
            "jump": p.pose.jump,
        })).collect::<Vec<_>>(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Pose;

    #[test]
    fn pesan_kabel_punya_jenis() {
        assert_eq!(bad(), "{\"t\":\"bad\"}");
        assert_eq!(full(), "{\"t\":\"full\"}");
        assert!(welcome("p1", "Siti").contains("\"t\":\"welcome\""));
        let body = near(&[Peer {
            id: "p2".into(),
            name: "Tamu #1".into(),
            pose: Pose { x: 1.0, y: 2.0, h: 0.0, yaw: 0.0, jump: false },
        }]);
        assert!(body.contains("\"t\":\"near\""));
        assert!(body.contains("Tamu #1"));
    }
}
