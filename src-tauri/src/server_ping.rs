use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    pub ping_ms: u64,
    pub version: String,
    pub motd: String,
    pub sample_players: Vec<String>,
}

impl Default for ServerStatus {
    fn default() -> Self {
        Self {
            online: false,
            players_online: 0,
            players_max: 10,
            ping_ms: 0,
            version: "26.3".to_string(),
            motd: "CalvosCraft".to_string(),
            sample_players: vec![],
        }
    }
}

fn write_varint(buf: &mut Vec<u8>, mut val: i32) {
    loop {
        let mut temp = (val & 0x7F) as u8;
        val = ((val as u32) >> 7) as i32;
        if val != 0 {
            temp |= 0x80;
        }
        buf.push(temp);
        if val == 0 {
            break;
        }
    }
}

fn write_string(buf: &mut Vec<u8>, s: &str) {
    write_varint(buf, s.len() as i32);
    buf.extend_from_slice(s.as_bytes());
}

async fn read_varint<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<i32, String> {
    let mut num_read = 0;
    let mut result = 0i32;
    loop {
        let byte = reader.read_u8().await.map_err(|e| e.to_string())?;
        let val = (byte & 0x7F) as i32;
        result |= val << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return Err("VarInt demasiado grande".into());
        }
        if (byte & 0x80) == 0 {
            break;
        }
    }
    Ok(result)
}

pub fn extract_motd(val: &serde_json::Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    let mut out = String::new();
    if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
        out.push_str(text);
    }
    if let Some(extra) = val.get("extra").and_then(|v| v.as_array()) {
        for item in extra {
            out.push_str(&extract_motd(item));
        }
    }
    out
}

pub async fn ping_server(host: &str, port: u16) -> ServerStatus {
    // A single lost answer does not mean that the server is down
    for wait in [0, 1500] {
        tokio::time::sleep(Duration::from_millis(wait)).await;
        if let Ok(Ok(status)) = timeout(Duration::from_secs(4), ping_inner(host, port)).await {
            return status;
        }
    }
    ServerStatus::default()
}

/// Whoever does not want to appear in the lists arrives as "Anonymous Player". Bedrock names start with a dot.
pub fn is_player_name(name: &str) -> bool {
    let plain = name.strip_prefix('.').unwrap_or(name);
    (1..=16).contains(&plain.len()) && plain.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What the server answers to a status request.
pub struct Answer {
    pub json: serde_json::Value,
    pub connect_ms: u64,
}

/// `address` is what the player would have written: the game receives it and does not check it.
pub async fn ask(host: &str, port: u16, address: &str) -> Result<Answer, String> {
    let start = Instant::now();
    let mut stream = TcpStream::connect((host, port))
        .await
        .map_err(|e| e.to_string())?;
    let connect_ms = start.elapsed().as_millis() as u64;

    // 1. Handshake packet (ID 0x00)
    let mut payload = Vec::new();
    write_varint(&mut payload, 0x00);
    write_varint(&mut payload, 769); // Protocol version
    write_string(&mut payload, address);
    payload.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut payload, 1); // Next state: status

    let mut packet = Vec::new();
    write_varint(&mut packet, payload.len() as i32);
    packet.extend_from_slice(&payload);
    stream.write_all(&packet).await.map_err(|e| e.to_string())?;

    // 2. Status Request packet (ID 0x00, empty)
    stream
        .write_all(&[0x01, 0x00])
        .await
        .map_err(|e| e.to_string())?;
    stream.flush().await.map_err(|e| e.to_string())?;

    // 3. Status Response
    let _packet_len = read_varint(&mut stream).await?;
    let packet_id = read_varint(&mut stream).await?;
    if packet_id != 0x00 {
        return Err("Respuesta inesperada del servidor".into());
    }
    let json_len = read_varint(&mut stream).await? as usize;
    if json_len > 1_048_576 {
        return Err("Respuesta demasiado grande".into());
    }
    let mut json_buf = vec![0u8; json_len];
    stream
        .read_exact(&mut json_buf)
        .await
        .map_err(|e| e.to_string())?;

    let json = serde_json::from_slice(&json_buf).map_err(|e| e.to_string())?;
    Ok(Answer { json, connect_ms })
}

async fn ping_inner(host: &str, port: u16) -> Result<ServerStatus, String> {
    let Answer { json: v, connect_ms } = ask(host, port, host).await?;
    let players_online = v
        .pointer("/players/online")
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u32;
    let players_max = v
        .pointer("/players/max")
        .and_then(|x| x.as_u64())
        .unwrap_or(10) as u32;
    let version = v
        .pointer("/version/name")
        .and_then(|x| x.as_str())
        .unwrap_or("26.3")
        .to_string();
    let motd = v
        .get("description")
        .map(extract_motd)
        .unwrap_or_else(|| "CalvosCraft".to_string());
    let sample_players = v
        .pointer("/players/sample")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                .filter(|n| is_player_name(n))
                .collect()
        })
        .unwrap_or_default();

    Ok(ServerStatus {
        online: true,
        players_online,
        players_max,
        ping_ms: connect_ms.max(1),
        version,
        motd,
        sample_players,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_of_players_are_shown() {
        for good in ["ItsNkrow", ".Calvo_12", "a", "abcdefghijklmnop"] {
            assert!(is_player_name(good), "{good}");
        }
        for bad in ["Anonymous Player", "", ".", "§aOferta", "abcdefghijklmnopq", "a-b"] {
            assert!(!is_player_name(bad), "{bad}");
        }
    }
}
