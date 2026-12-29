//! Satu koneksi WebSocket: hello, pose, chat publik, kirim tetangga.

use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};

use crate::city::Pose;
use crate::hub::{AdmitError, Hub, Seat};
use crate::protocol::{self, ChatMsg, Hello, PoseMsg, Wire};

pub const MAX_MSG: usize = 2048;
const POSE_MIN: Duration = Duration::from_millis(40);
const HELLO_WAIT: Duration = Duration::from_secs(5);
const NEAR_EVERY: Duration = Duration::from_millis(100);

pub async fn serve(socket: WebSocket, hub: Hub) {
    hub.open_socket();
    serve_inner(socket, &hub).await;
    hub.close_socket();
}

async fn serve_inner(socket: WebSocket, hub: &Hub) {
    let (mut sink, mut stream) = socket.split();
    let Some(hello) = read_hello(&mut stream).await else {
        return;
    };
    if hello.t != "hello" {
        let _ = send(&mut sink, protocol::bad()).await;
        return;
    }
    let Seat { room, id, name } = match hub
        .admit(&hello.ticket, hello.city.as_deref(), Instant::now())
        .await
    {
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
        room.leave(&id).await;
        return;
    }

    let writer_room = room.clone();
    let writer_id = id.clone();
    let mut chat_rx = room.subscribe_chat();
    let writer = tokio::spawn(async move {
        let mut tick = tokio::time::interval(NEAR_EVERY);
        loop {
            tokio::select! {
                _ = tick.tick() => {
                    let Some(peers) = writer_room.nearest(&writer_id).await else {
                        break;
                    };
                    if send(&mut sink, protocol::near(&peers)).await.is_err() {
                        break;
                    }
                }
                line = chat_rx.recv() => {
                    match line {
                        Ok(line) => {
                            if send(&mut sink, protocol::chat(&line)).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });

    let mut last_pose = Instant::now() - POSE_MIN;
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        if text.len() > MAX_MSG {
            break;
        }
        let Ok(wire) = serde_json::from_str::<Wire>(&text) else {
            continue;
        };
        let now = Instant::now();
        if wire.t == "chat" {
            let Ok(chat) = serde_json::from_str::<ChatMsg>(&text) else {
                continue;
            };
            if !room.say(&id, &chat.text, now).await {
                break;
            }
            continue;
        }
        if wire.t != "pose" {
            continue;
        }
        let Ok(pose) = serde_json::from_str::<PoseMsg>(&text) else {
            continue;
        };
        if now.duration_since(last_pose) < POSE_MIN {
            continue;
        }
        last_pose = now;
        let alive = room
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

    room.leave(&id).await;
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
