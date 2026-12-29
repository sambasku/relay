//! Satu koneksi WebSocket: hello, pose, kirim tetangga.

use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};

use crate::city::Pose;
use crate::hub::{AdmitError, Hub};
use crate::protocol::{self, Hello, PoseMsg};

pub const MAX_MSG: usize = 2048;
const POSE_MIN: Duration = Duration::from_millis(40);
const HELLO_WAIT: Duration = Duration::from_secs(5);
const NEAR_EVERY: Duration = Duration::from_millis(100);

pub async fn serve(socket: WebSocket, hub: Hub) {
    hub.open_socket();
    serve_inner(socket, hub.clone()).await;
    hub.close_socket();
}

async fn serve_inner(socket: WebSocket, hub: Hub) {
    let (mut sink, mut stream) = socket.split();
    let Some(hello) = read_hello(&mut stream).await else {
        return;
    };
    if hello.t != "hello" {
        let _ = send(&mut sink, protocol::bad()).await;
        return;
    }
    let (id, name) = match hub.admit(&hello.ticket, Instant::now()).await {
        Ok(ok) => ok,
        Err(AdmitError::Full) => {
            let _ = send(&mut sink, protocol::full()).await;
            return;
        }
        Err(AdmitError::Bad) => {
            let _ = send(&mut sink, protocol::bad()).await;
            return;
        }
    };
    if send(&mut sink, protocol::welcome(&id, &name)).await.is_err() {
        hub.leave(&id).await;
        return;
    }

    let writer_hub = hub.clone();
    let writer_id = id.clone();
    let writer = tokio::spawn(async move {
        let mut tick = tokio::time::interval(NEAR_EVERY);
        loop {
            tick.tick().await;
            let Some(peers) = writer_hub.nearest(&writer_id).await else {
                break;
            };
            if send(&mut sink, protocol::near(&peers)).await.is_err() {
                break;
            }
        }
    });

    let mut last_pose = Instant::now() - POSE_MIN;
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        if text.len() > MAX_MSG {
            break;
        }
        let Ok(pose) = serde_json::from_str::<PoseMsg>(&text) else {
            continue;
        };
        if pose.t != "pose" {
            continue;
        }
        let now = Instant::now();
        if now.duration_since(last_pose) < POSE_MIN {
            continue;
        }
        last_pose = now;
        let alive = hub
            .pose(
                &id,
                Pose { x: pose.x, y: pose.y, h: pose.h, yaw: pose.yaw, jump: pose.jump },
                now,
            )
            .await;
        if !alive {
            break;
        }
    }

    hub.leave(&id).await;
    writer.abort();
}

async fn read_hello(
    stream: &mut futures_util::stream::SplitStream<WebSocket>,
) -> Option<Hello> {
    let hello = match tokio::time::timeout(HELLO_WAIT, stream.next()).await {
        Ok(Some(Ok(Message::Text(text)))) if text.len() <= MAX_MSG => text.to_string(),
        _ => return None,
    };
    serde_json::from_str(&hello).ok()
}

async fn send(
    sink: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    body: String,
) -> Result<(), axum::Error> {
    sink.send(Message::Text(body.into())).await
}
