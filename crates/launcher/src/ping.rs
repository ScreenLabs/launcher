//! Asks a Minecraft server how it is doing (the "server list ping").
//! The protocol handling follows PandoraLauncher's `server_list_pinger.rs`.

use std::{
    io::{self, Error, ErrorKind},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use schema::{server_status::ServerStatus, text_component::FlatTextComponent};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const MINECRAFT_PORT: u16 = 25565;
const TIMEOUT: Duration = Duration::from_secs(5);
/// "I am only asking for the status", accepted by every server version.
const STATUS_PROTOCOL: i32 = -1;
const MAX_PACKET: i32 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PingResult {
    pub online: i32,
    pub max: i32,
    pub latency_ms: u64,
    pub motd: String,
    pub description: FlatTextComponent,
    pub icon: Option<Vec<u8>>,
    pub version: String,
}

/// Splits `host`, `host:port` and `[ipv6]:port`.
pub fn split_host_port(address: &str) -> (String, Option<u16>) {
    let address = address.trim();
    if let Some(rest) = address.strip_prefix('[')
        && let Some((host, after)) = rest.split_once(']')
    {
        return (host.to_string(), after.strip_prefix(':').and_then(|port| port.parse().ok()));
    }
    match address.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => match port.parse() {
            Ok(port) => (host.to_string(), Some(port)),
            Err(_) => (address.to_string(), None),
        },
        _ => (address.to_string(), None),
    }
}

pub(crate) fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut value = value as u32;
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

pub(crate) fn read_varint(input: &mut &[u8]) -> io::Result<i32> {
    let mut value: u32 = 0;
    for position in 0..5 {
        let Some((&byte, rest)) = input.split_first() else {
            return Err(Error::new(ErrorKind::UnexpectedEof, "número cortado"));
        };
        *input = rest;
        value |= ((byte & 0x7f) as u32) << (7 * position);
        if byte & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(Error::new(ErrorKind::InvalidData, "número longo demais"))
}

/// Reads the JSON a server answers with. `latency_ms` is left at zero.
pub(crate) fn parse_status(json: &str) -> io::Result<PingResult> {
    let status: ServerStatus = serde_json::from_str(json).map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    let players = status.players.unwrap_or_default();
    Ok(PingResult {
        online: players.online,
        max: players.max,
        latency_ms: 0,
        motd: plain_motd(&status.description.content),
        description: status.description,
        icon: status.favicon.as_deref()
            .and_then(|uri| uri.strip_prefix("data:image/png;base64,"))
            .filter(|data| data.len() <= 65536)
            .and_then(|data| STANDARD.decode(data).ok())
            .filter(|png| png.get(16..24) == Some(&[0, 0, 0, 64, 0, 0, 0, 64]))
            .and_then(|png| crate::icons::icon_from_image(&png)),
        version: status.version.map(|version| version.name.to_string()).unwrap_or_default(),
    })
}

/// Drops the old "§x" colour codes and the padding servers use to centre text.
fn plain_motd(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '§' {
            characters.next();
        } else {
            plain.push(character);
        }
    }
    plain.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

fn write_string(out: &mut Vec<u8>, value: &str) {
    write_varint(out, value.len() as i32);
    out.extend_from_slice(value.as_bytes());
}

async fn send_packet(stream: &mut TcpStream, body: &[u8]) -> io::Result<()> {
    let mut packet = Vec::with_capacity(body.len() + 5);
    write_varint(&mut packet, body.len() as i32);
    packet.extend_from_slice(body);
    stream.write_all(&packet).await
}

async fn receive_packet(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    // The length is a varint: read it one byte at a time.
    let mut length_bytes = Vec::with_capacity(5);
    loop {
        let byte = stream.read_u8().await?;
        length_bytes.push(byte);
        if byte & 0x80 == 0 {
            break;
        }
        if length_bytes.len() == 5 {
            return Err(Error::new(ErrorKind::InvalidData, "tamanho de pacote inválido"));
        }
    }
    let length = read_varint(&mut &length_bytes[..])?;
    if length <= 0 || length > MAX_PACKET {
        return Err(Error::new(ErrorKind::InvalidData, "tamanho de pacote inválido"));
    }
    let mut body = vec![0; length as usize];
    stream.read_exact(&mut body).await?;
    Ok(body)
}

/// Follows the `_minecraft._tcp` record, the way the game does for an
/// address without a port.
async fn srv_lookup(host: &str) -> Option<(String, u16)> {
    let resolver = hickory_resolver::Resolver::builder_tokio().ok()?.build();
    let lookup = resolver.srv_lookup(format!("_minecraft._tcp.{host}")).await.ok()?;
    let record = lookup.iter().next()?;
    let target = record.target().to_utf8();
    Some((target.trim_end_matches('.').to_string(), record.port()))
}

async fn exchange(host: &str, port: u16) -> io::Result<PingResult> {
    let mut stream = TcpStream::connect((host, port)).await?;
    stream.set_nodelay(true)?;

    let mut handshake = Vec::new();
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, STATUS_PROTOCOL);
    write_string(&mut handshake, host);
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1); // next state: status
    send_packet(&mut stream, &handshake).await?;
    send_packet(&mut stream, &[0x00]).await?;

    let started = Instant::now();
    let response = receive_packet(&mut stream).await?;
    let mut body = &response[..];
    if read_varint(&mut body)? != 0x00 {
        return Err(Error::new(ErrorKind::InvalidData, "resposta inesperada do servidor"));
    }
    let length = read_varint(&mut body)?;
    let json = usize::try_from(length)
        .ok()
        .and_then(|length| body.get(..length))
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .ok_or_else(|| Error::new(ErrorKind::InvalidData, "status do servidor ilegível"))?;
    let mut result = parse_status(json)?;
    result.latency_ms = started.elapsed().as_millis() as u64;

    // A ping packet measures the round trip without the cost of building the status.
    let mut ping = vec![0x01];
    ping.extend_from_slice(&0_i64.to_be_bytes());
    let pinged = Instant::now();
    if send_packet(&mut stream, &ping).await.is_ok() && receive_packet(&mut stream).await.is_ok() {
        result.latency_ms = pinged.elapsed().as_millis() as u64;
    }
    Ok(result)
}

/// Pings `address` (`host` or `host:port`), giving up after five seconds.
pub async fn ping(address: &str) -> io::Result<PingResult> {
    let (host, port) = split_host_port(address);
    tokio::time::timeout(TIMEOUT, async {
        let (host, port) = match port {
            Some(port) => (host, port),
            None => srv_lookup(&host).await.unwrap_or((host, MINECRAFT_PORT)),
        };
        exchange(&host, port).await
    })
    .await
    .map_err(|_| Error::new(ErrorKind::TimedOut, "o servidor não respondeu a tempo"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 25565, 2097151, i32::MAX, -1, i32::MIN] {
            let mut bytes = Vec::new();
            write_varint(&mut bytes, value);
            let mut input = &bytes[..];
            assert_eq!(read_varint(&mut input).unwrap(), value, "{value}");
            assert!(input.is_empty(), "{value}");
        }
    }

    #[test]
    fn varint_known_encodings() {
        let encode = |value| {
            let mut bytes = Vec::new();
            write_varint(&mut bytes, value);
            bytes
        };
        assert_eq!(encode(0), [0x00]);
        assert_eq!(encode(128), [0x80, 0x01]);
        assert_eq!(encode(25565), [0xdd, 0xc7, 0x01]);
        assert_eq!(encode(-1), [0xff, 0xff, 0xff, 0xff, 0x0f]);
    }

    #[test]
    fn varint_rejects_truncated_and_overlong() {
        assert!(read_varint(&mut &[0x80][..]).is_err());
        assert!(read_varint(&mut &[][..]).is_err());
        assert!(read_varint(&mut &[0x80, 0x80, 0x80, 0x80, 0x80, 0x01][..]).is_err());
    }

    #[test]
    fn split_host_port_cases() {
        assert_eq!(split_host_port("redescreen.com"), ("redescreen.com".to_string(), None));
        assert_eq!(split_host_port(" redescreen.com:25570 "), ("redescreen.com".to_string(), Some(25570)));
        assert_eq!(split_host_port("[::1]:25565"), ("::1".to_string(), Some(25565)));
        assert_eq!(split_host_port("[::1]"), ("::1".to_string(), None));
        assert_eq!(split_host_port("host:notaport"), ("host:notaport".to_string(), None));
    }

    const STATUS: &str = r#"{"version":{"name":"Paper 1.21.11","protocol":774},"players":{"max":500,"online":83,"sample":[]},"description":{"text":"","extra":[{"text":"Rede ","color":"gold"},{"text":"Screen","bold":true}]},"favicon":"data:image/png;base64,AAAA"}"#;

    #[test]
    fn parses_status_json() {
        let status = parse_status(STATUS).unwrap();
        assert_eq!(status.online, 83);
        assert_eq!(status.max, 500);
        assert_eq!(status.version, "Paper 1.21.11");
        assert_eq!(status.motd, "Rede Screen");
        assert_eq!(status.description.runs[0].style.colour, Some(0xffaa00));
        assert_eq!(status.description.runs[1].style.bold, Some(true));
        assert!(status.icon.is_none());
    }

    #[test]
    fn status_with_legacy_text_and_missing_parts() {
        let status = parse_status(r#"{"description":"§6Rede §lScreen\n  §7segunda linha  "}"#).unwrap();
        assert_eq!(status.motd, "Rede Screen\nsegunda linha");
        assert_eq!((status.online, status.max), (0, 0));
        assert_eq!(status.version, "");
        assert!(parse_status("not json").is_err());
    }

    #[tokio::test]
    async fn pings_a_local_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let handshake = receive_packet(&mut stream).await.unwrap();
            assert_eq!(handshake[0], 0x00);
            assert_eq!(receive_packet(&mut stream).await.unwrap(), [0x00]);
            let mut response = vec![0x00];
            write_string(&mut response, STATUS);
            send_packet(&mut stream, &response).await.unwrap();
            let ping = receive_packet(&mut stream).await.unwrap();
            send_packet(&mut stream, &ping).await.unwrap();
        });

        let result = ping(&address).await.unwrap();

        assert_eq!((result.online, result.max), (83, 500));
    }

    #[tokio::test]
    async fn closed_port_is_an_error_not_a_hang() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        drop(listener);
        assert!(ping(&address).await.is_err());
    }

    #[tokio::test]
    #[ignore = "talks to the real server"]
    async fn live_redescreen_ping() {
        let result = ping("redescreen.com").await.unwrap();
        println!("{result:?}");
        assert!(result.max > 0);
    }
}
