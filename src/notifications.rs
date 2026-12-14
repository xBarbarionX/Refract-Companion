use serde_json::{json, Value};
use std::{
    net::{SocketAddr, TcpStream},
    time::Duration,
};
pub fn payload(
    title: &str,
    body: &str,
    level: &str,
    duration: f32,
    id: Option<&str>,
) -> Result<Value, String> {
    if title.trim().is_empty() && body.trim().is_empty() {
        return Err("Title or body required".into());
    }
    if !["info", "success", "warning", "error"].contains(&level)
        || !(0.5..=300.0).contains(&duration)
    {
        return Err("Invalid level or duration".into());
    }
    let mut p = json!({"refract":1,"title":title,"body":body,"source":"Refract Companion","level":level,"duration":duration});
    if let Some(id) = id {
        p["id"] = json!(id);
    }
    if p.to_string().len() > 65536 {
        return Err("Payload exceeds 64 KiB".into());
    }
    Ok(p)
}
pub fn ack(s: &str, id: Option<&str>) -> Result<String, String> {
    if s.len() > 65536 {
        return Err("Response too large".into());
    }
    let v: Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
    let a = v["id"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Missing ACK ID")?;
    if v["refract"].as_i64() != Some(1) || id.is_some_and(|i| i != a) {
        return Err("Unexpected ACK".into());
    }
    Ok(a.into())
}
pub fn send(p: Value, live: bool) -> Result<String, String> {
    let id = p["id"].as_str();
    if !live {
        return ack(
            &json!({"refract":1,"id":id.unwrap_or("simulated-notification")}).to_string(),
            id,
        );
    }
    send_to(
        p,
        SocketAddr::from(([127, 0, 0, 1], 42070)),
        Duration::from_secs(4),
    )
}
pub type Socket = tungstenite::WebSocket<TcpStream>;
fn send_to(p: Value, addr: SocketAddr, timeout: Duration) -> Result<String, String> {
    exchange_on(&mut connect(addr, timeout)?, p)
}
fn connect(addr: SocketAddr, timeout: Duration) -> Result<Socket, String> {
    let stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("Connection failed. {e}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(65536))
        .max_frame_size(Some(65536));
    let (ws, _) = tungstenite::client::client_with_config(
        format!("ws://{addr}/?client=RefractCompanion"),
        stream,
        Some(config),
    )
    .map_err(|e| e.to_string())?;
    Ok(ws)
}
pub fn manual(
    p: Value,
    live: bool,
    previous: Option<Socket>,
) -> Result<(String, Option<Socket>), String> {
    if !live {
        return send(p, false).map(|id| (id, None));
    }
    let mut socket = if p.get("id").is_some() {
        previous.ok_or("Original connection closed. Send a fresh notification.")?
    } else {
        connect(
            SocketAddr::from(([127, 0, 0, 1], 42070)),
            Duration::from_secs(4),
        )?
    };
    let id = exchange_on(&mut socket, p)?;
    Ok((id, Some(socket)))
}
fn exchange_on(ws: &mut Socket, p: Value) -> Result<String, String> {
    let id = p["id"].as_str();
    ws.send(tungstenite::Message::Text(p.to_string().into()))
        .map_err(|e| e.to_string())?;
    // Refract may send a keepalive before the acknowledgement.
    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    for _ in 0..16 {
        let remaining = deadline
            .checked_duration_since(std::time::Instant::now())
            .ok_or("Refract did not respond in time.")?;
        ws.get_mut()
            .set_read_timeout(Some(remaining))
            .map_err(|e| e.to_string())?;
        match ws.read().map_err(|e| e.to_string())? {
            tungstenite::Message::Text(s) => return ack(s.as_str(), id),
            tungstenite::Message::Ping(_) => ws.flush().map_err(|e| e.to_string())?,
            tungstenite::Message::Pong(_) => {}
            _ => {
                return Err("Refract closed the connection or sent an unexpected response.".into())
            }
        }
    }
    Err("No acknowledgement received from Refract.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline() {
        let p = payload("test", "body", "info", 8.0, None).unwrap();
        let id = send(p, false).unwrap();
        assert_eq!(
            send(
                payload("test", "update", "info", 8.0, Some(&id)).unwrap(),
                false
            )
            .unwrap(),
            id
        );
        assert!(ack("{\"refract\":1,\"id\":\"wrong\"}", Some(&id)).is_err());
        assert!(payload("", "", "info", 8.0, None).is_err());
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    #[test]
    fn rejects_invalid() {
        for s in [
            "{}",
            "not json",
            r#"{"refract":1,"id":42}"#,
            r#"{"refract":2,"id":"x"}"#,
            r#"{"refract":1,"id":" "}"#,
        ] {
            assert!(ack(s, None).is_err());
        }
        assert!(ack(&"x".repeat(65537), None).is_err());
        assert!(payload("a", "b", "bad", 8.0, None).is_err());
        assert!(payload("a", "b", "info", 0.0, None).is_err());
        assert!(payload("a", &"x".repeat(65537), "info", 8.0, None).is_err());
    }
}

#[cfg(test)]
mod mock_tests {
    use super::*;
    fn exchange(reply: &str, expected: Option<&str>) -> Result<String, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let reply = reply.to_owned();
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let msg = ws.read().unwrap();
            assert!(matches!(msg, tungstenite::Message::Text(_)));
            ws.send(tungstenite::Message::Text(reply.into())).unwrap();
        });
        let result = send_to(
            payload("mock", "test", "info", 8.0, expected).unwrap(),
            addr,
            Duration::from_secs(2),
        );
        worker.join().unwrap();
        result
    }
    #[test]
    fn mock_send() {
        assert_eq!(
            exchange(r#"{"refract":1,"id":"mock-1"}"#, None).unwrap(),
            "mock-1"
        );
    }
    #[test]
    fn mock_update() {
        assert_eq!(
            exchange(r#"{"refract":1,"id":"mock-1"}"#, Some("mock-1")).unwrap(),
            "mock-1"
        );
    }
    #[test]
    fn mock_wrong_id() {
        assert!(exchange(r#"{"refract":1,"id":"wrong"}"#, Some("mock-1")).is_err());
    }
    #[test]
    fn mock_malformed() {
        assert!(exchange("not json", None).is_err());
    }
}

#[test]
fn update_reuses_socket() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        for expected in [None, Some("first")] {
            let msg = ws.read().unwrap();
            let v: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
            assert_eq!(v["id"].as_str(), expected);
            ws.send(tungstenite::Message::Text(
                json!({"refract":1,"id":"first"}).to_string().into(),
            ))
            .unwrap();
        }
    });
    let mut socket = connect(addr, Duration::from_secs(2)).unwrap();
    let id = exchange_on(&mut socket, payload("A", "B", "info", 8., None).unwrap()).unwrap();
    let p = payload("A", "C", "success", 8., Some(&id)).unwrap();
    assert!(manual(p.clone(), true, None).is_err());
    assert_eq!(manual(p, true, Some(socket)).unwrap().0, id);
    worker.join().unwrap();
}

#[test]
fn ping_before_ack() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let t = std::thread::spawn(move || {
        let (s, _) = server.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut ws = tungstenite::accept(s).unwrap();
        let _ = ws.read().unwrap();
        ws.send(tungstenite::Message::Ping(vec![1].into())).unwrap();
        assert!(matches!(ws.read().unwrap(), tungstenite::Message::Pong(_)));
        ws.send(tungstenite::Message::Text(
            json!({"refract":1,"id":"ok"}).to_string().into(),
        ))
        .unwrap();
    });
    assert_eq!(
        send_to(json!({}), addr, Duration::from_secs(3)).unwrap(),
        "ok"
    );
    t.join().unwrap();
}
