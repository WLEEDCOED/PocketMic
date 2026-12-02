use std::time::Duration;

use anyhow::{bail, Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{protocol::WebSocketConfig, Message},
    MaybeTlsStream, WebSocketStream,
};

use crate::cloud::Cloud;

pub struct Channel {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    topic: String,
    serial: u64,
    heartbeat: Option<String>,
}

impl Channel {
    pub async fn open(cloud: &Cloud, topic: &str) -> Result<Self> {
        let mut url = cloud.supabase.join("realtime/v1/websocket")?;
        let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
        url.set_scheme(scheme)
            .map_err(|_| anyhow::anyhow!("Invalid signaling URL"))?;
        url.query_pairs_mut()
            .append_pair("apikey", &cloud.public_key)
            .append_pair("vsn", "1.0.0");
        let config = WebSocketConfig::default()
            .max_message_size(Some(64 * 1024))
            .max_frame_size(Some(64 * 1024));
        let (socket, _) = connect_async_with_config(url.as_str(), Some(config), false)
            .await
            .map_err(|_| anyhow::anyhow!("Could not connect to Supabase Realtime"))?;
        let mut channel = Self {
            socket,
            topic: format!("realtime:{topic}"),
            serial: 0,
            heartbeat: None,
        };
        let access_token = cloud.token().await?;
        let topic = channel.topic.clone();
        let reference = channel.send(&topic, "phx_join", json!({
            "config": {"broadcast":{"self": false, "ack": true}, "presence":{"enabled":false}, "postgres_changes":[], "private": true},
            "access_token": access_token
        })).await?;
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let message = channel.read().await?;
                if message["ref"].as_str() == Some(&reference) && message["event"] == "phx_reply" {
                    if message["payload"]["status"] != "ok" {
                        bail!("Private signaling was rejected");
                    }
                    return Ok(());
                }
            }
        })
        .await
        .context("Private signaling join timed out")??;
        Ok(channel)
    }

    async fn send(&mut self, topic: &str, event: &str, payload: Value) -> Result<String> {
        self.serial += 1;
        let reference = self.serial.to_string();
        let frame = json!({ "topic": topic, "event": event, "payload": payload, "ref": reference });
        self.socket
            .send(Message::Text(frame.to_string().into()))
            .await
            .context("Realtime send failed")?;
        Ok(reference)
    }

    async fn read(&mut self) -> Result<Value> {
        loop {
            match self
                .socket
                .next()
                .await
                .context("Realtime connection ended")??
            {
                Message::Text(text) => {
                    return serde_json::from_str(&text).context("Malformed Realtime envelope")
                }
                Message::Close(_) => bail!("Realtime connection closed"),
                _ => {}
            }
        }
    }

    pub async fn broadcast(&mut self, value: Value) -> Result<()> {
        let topic = self.topic.clone();
        self.send(
            &topic,
            "broadcast",
            json!({ "type": "broadcast", "event": "signal", "payload": value }),
        )
        .await?;
        Ok(())
    }

    pub async fn heartbeat(&mut self, cloud: &Cloud) -> Result<()> {
        if self.heartbeat.is_some() {
            bail!("Realtime heartbeat timed out");
        }
        self.heartbeat = Some(self.send("phoenix", "heartbeat", json!({})).await?);
        let topic = self.topic.clone();
        self.send(
            &topic,
            "access_token",
            json!({ "access_token": cloud.token().await? }),
        )
        .await?;
        Ok(())
    }

    pub async fn receive(&mut self) -> Result<Option<Value>> {
        let frame = self.read().await?;
        if frame["topic"] == "phoenix" && frame["ref"].as_str() == self.heartbeat.as_deref() {
            self.heartbeat = None;
        }
        if frame["topic"] != self.topic {
            return Ok(None);
        }
        if matches!(frame["event"].as_str(), Some("phx_error" | "phx_close")) {
            bail!("Private signaling disconnected");
        }
        if frame["event"] == "broadcast" && frame["payload"]["event"] == "signal" {
            return Ok(frame["payload"].get("payload").cloned());
        }
        Ok(None)
    }

    pub async fn close(&mut self) {
        let _ = self.socket.close(None).await;
    }
}
