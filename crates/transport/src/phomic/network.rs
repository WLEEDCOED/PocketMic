use super::{pcm_packet, Receiver};
use anyhow::{bail, Context, Result};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream, UdpSocket},
    time::{Duration, Instant},
};

fn socket(stream: &TcpStream) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.set_nodelay(true)?;
    Ok(())
}
fn send(stream: &mut TcpStream, value: Value) -> Result<()> {
    stream.write_all(&serde_json::to_vec(&value)?)?;
    stream.write_all(b"\n")?;
    Ok(())
}
fn byte(stream: &mut TcpStream, r: &Receiver, deadline: Instant) -> Result<u8> {
    let mut b = [0];
    read_frame(stream, r, &mut b, deadline)?;
    Ok(b[0])
}
fn read_frame(
    stream: &mut TcpStream,
    r: &Receiver,
    mut remaining: &mut [u8],
    deadline: Instant,
) -> Result<()> {
    while !remaining.is_empty() {
        if r.stopped() || Instant::now() > deadline {
            bail!("Phomic control timeout");
        }
        match stream.read(remaining) {
            Ok(0) => bail!("Phomic connection closed"),
            Ok(count) => {
                remaining = &mut remaining[count..];
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn line(stream: &mut TcpStream, r: &Receiver, first: u8, deadline: Instant) -> Result<Value> {
    let mut bytes = vec![first];
    while bytes.last() != Some(&b'\n') {
        if bytes.len() >= 4096 {
            bail!("Phomic control line exceeds limit");
        }
        bytes.push(byte(stream, r, deadline)?);
    }
    Ok(serde_json::from_slice(&bytes)?)
}
fn hello(stream: &mut TcpStream, r: &Receiver, usb: bool) -> Result<u32> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let first = byte(stream, r, deadline)?;
    let message = line(stream, r, first, deadline)?;
    if message["type"] != "hello"
        || message["version"] != 1
        || message["sampleRate"] != 48000
        || message["channels"] != 1
        || message["frameSamples"] != 480
    {
        send(
            stream,
            json!({"type":"error","message":"Unsupported audio format"}),
        )?;
        bail!("Unsupported Phomic hello");
    }
    if !usb && message["code"].as_str() != Some(&r.code) {
        send(
            stream,
            json!({"type":"error","reason":"pairing","pcId":r.pc_id,"name":r.name,"message":"Wrong pairing code."}),
        )?;
        bail!("Pairing code rejected");
    }
    let session = rand::random::<u32>();
    let mut welcome =
        json!({"type":"welcome","version":1,"name":r.name,"pcId":r.pc_id,"session":session});
    if usb {
        welcome["transport"] = json!("usb");
    } else {
        welcome["udpPort"] = json!(50505);
    }
    send(stream, welcome)?;
    let mut state = r.status.lock().unwrap();
    state.state = "connected".into();
    state.error = None;
    state.muted = false;
    r.silent.store(false, std::sync::atomic::Ordering::Release);
    state.phone = Some(
        message["name"]
            .as_str()
            .unwrap_or("iPhone")
            .chars()
            .filter(|c| !c.is_control())
            .take(36)
            .collect(),
    );
    Ok(session)
}
fn control(stream: &mut TcpStream, r: &Receiver, message: Value) -> Result<bool> {
    match message["type"].as_str() {
        Some("ping") => send(stream, json!({"type":"pong","id":message["id"]}))?,
        Some("mute") => r.mute(message["muted"].as_bool().unwrap_or(true)),
        Some("bye") => return Ok(false),
        _ => bail!("Unexpected Phomic control message"),
    };
    Ok(true)
}

pub fn wifi(r: &Receiver) -> Result<()> {
    let tcp =
        TcpListener::bind(("0.0.0.0", 50505)).context("Cannot listen on Phomic TCP port 50505")?;
    tcp.set_nonblocking(true)?;
    let udp = UdpSocket::bind(("0.0.0.0", 50505))?;
    udp.set_read_timeout(Some(Duration::from_millis(50)))?;
    let discovery = ServiceDaemon::new()?;
    let host = format!("pocketmic-{}.local.", r.pc_id);
    let info = ServiceInfo::new(
        "_phomic._tcp.local.",
        &r.name,
        &host,
        "",
        50505,
        [("v", "1"), ("id", r.pc_id.as_str()), ("pair", "1")].as_slice(),
    )?
    .enable_addr_auto();
    let fullname = info.get_fullname().to_string();
    discovery.register(info)?;
    r.state("listening");
    while !r.stopped() {
        match tcp.accept() {
            Ok((mut stream, peer)) => {
                if !local(peer.ip()) {
                    continue;
                }
                socket(&stream)?;
                if let Ok(session) = hello(&mut stream, r, false) {
                    std::thread::scope(|scope| {
                        scope.spawn(|| {
                            let mut buf = [0u8; 973];
                            while !r.stopped() && r.status.lock().unwrap().state == "connected" {
                                if let Ok((n, from)) = udp.recv_from(&mut buf) {
                                    if from.ip() == peer.ip() {
                                        if let Ok(packet) = pcm_packet(&buf[..n], session) {
                                            r.emit(packet);
                                        }
                                    }
                                }
                            }
                        });
                        let result = (|| -> Result<()> {
                            while !r.stopped() {
                                let deadline = Instant::now() + Duration::from_secs(6);
                                let first = byte(&mut stream, r, deadline)?;
                                let message = line(&mut stream, r, first, deadline)?;
                                if !control(&mut stream, r, message)? {
                                    break;
                                }
                            }
                            Ok(())
                        })();
                        let _ = result;
                        let _ = send(&mut stream, json!({"type":"bye"}));
                        r.state("listening");
                    });
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(e) => {
                let _ = discovery.shutdown();
                return Err(e.into());
            }
        }
    }
    let _ = discovery.unregister(&fullname);
    let _ = discovery.shutdown();
    Ok(())
}
fn local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(_) => false,
    }
}

fn mux_connect(address: &str) -> Result<TcpStream> {
    let stream = TcpStream::connect_timeout(&address.parse()?, Duration::from_secs(1))
        .context("Apple usbmux service unavailable. Install or start Apple Devices")?;
    socket(&stream)?;
    Ok(stream)
}
fn mux_send(stream: &mut TcpStream, kind: &str, id: Option<u64>) -> Result<()> {
    let mut dictionary = plist::Dictionary::new();
    dictionary.insert("MessageType".into(), kind.into());
    dictionary.insert("ClientVersionString".into(), "PocketMic".into());
    dictionary.insert("ProgName".into(), "PocketMic".into());
    dictionary.insert("kLibUSBMuxVersion".into(), 3u64.into());
    if let Some(id) = id {
        dictionary.insert("DeviceID".into(), id.into());
        dictionary.insert("PortNumber".into(), (50505u16.to_be() as u64).into());
    }
    let mut body = Vec::new();
    plist::Value::Dictionary(dictionary).to_writer_xml(&mut body)?;
    let tag = if id.is_some() { 2 } else { 1 };
    for n in [body.len() as u32 + 16, 1, 8, tag] {
        stream.write_all(&n.to_le_bytes())?;
    }
    stream.write_all(&body)?;
    Ok(())
}
fn mux_message(stream: &mut TcpStream, r: &Receiver) -> Result<(u32, plist::Value)> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut header = [0; 16];
    read_frame(stream, r, &mut header, deadline)?;
    let length = u32::from_le_bytes(header[..4].try_into()?) as usize;
    if !(16..=65536).contains(&length)
        || u32::from_le_bytes(header[4..8].try_into()?) != 1
        || u32::from_le_bytes(header[8..12].try_into()?) != 8
    {
        bail!("Invalid usbmux header");
    }
    let mut body = vec![0; length - 16];
    read_frame(stream, r, &mut body, deadline)?;
    Ok((
        u32::from_le_bytes(header[12..16].try_into()?),
        plist::Value::from_reader_xml(body.as_slice())?,
    ))
}
fn mux_read(stream: &mut TcpStream, r: &Receiver) -> Result<plist::Value> {
    Ok(mux_message(stream, r)?.1)
}
fn mux_result(stream: &mut TcpStream, r: &Receiver, expected_tag: u32) -> Result<u64> {
    let (tag, value) = mux_message(stream, r)?;
    let d = value.as_dictionary().context("Invalid usbmux response")?;
    if tag != expected_tag
        || d.get("MessageType").and_then(plist::Value::as_string) != Some("Result")
    {
        bail!("Unexpected usbmux response or transaction tag");
    }
    d.get("Number")
        .and_then(plist::Value::as_unsigned_integer)
        .context("Missing usbmux result number")
}
pub fn usb(r: &Receiver) -> Result<()> {
    while !r.stopped() {
        if let Err(error) = usb_at(r, "127.0.0.1:27015") {
            if r.stopped() {
                break;
            }
            r.state("waiting_for_apple");
            r.status.lock().unwrap().error = Some(format!("{error:#}"));
        }
        // Recover when Apple Devices is installed/started or its service restarts.
        for _ in 0..30 {
            if r.stopped() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    Ok(())
}
fn usb_at(r: &Receiver, address: &str) -> Result<()> {
    let mut listen = mux_connect(address)?;
    mux_send(&mut listen, "Listen", None)?;
    if mux_result(&mut listen, r, 1)? != 0 {
        bail!("Apple usbmux rejected device discovery");
    }
    r.status.lock().unwrap().error = None;
    r.state("waiting_for_device");
    let mut devices = std::collections::BTreeSet::new();
    while !r.stopped() {
        let mut available = [0];
        let readable = match listen.peek(&mut available) {
            Ok(0) => bail!("Apple usbmux service disconnected"),
            Ok(_) => true,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                false
            }
            Err(e) => return Err(e.into()),
        };
        if readable {
            let event = mux_read(&mut listen, r)?;
            let id = event
                .as_dictionary()
                .and_then(|d| d.get("DeviceID"))
                .and_then(plist::Value::as_unsigned_integer);
            match event
                .as_dictionary()
                .and_then(|d| d.get("MessageType"))
                .and_then(plist::Value::as_string)
            {
                Some("Attached")
                    if event
                        .as_dictionary()
                        .and_then(|d| d.get("Properties"))
                        .and_then(|v| v.as_dictionary().and_then(|d| d.get("ConnectionType")))
                        .and_then(plist::Value::as_string)
                        == Some("USB") =>
                {
                    if let Some(id) = id.filter(|_| devices.len() < 32) {
                        devices.insert(id);
                    }
                }
                Some("Detached") => {
                    if let Some(id) = id {
                        devices.remove(&id);
                    }
                }
                _ => {}
            }
        }
        r.state(if devices.is_empty() {
            "waiting_for_device"
        } else {
            "waiting_for_phomic"
        });
        for id in &devices {
            if r.stopped() {
                break;
            }
            let Ok(mut stream) = mux_connect(address) else {
                continue;
            };
            let result = (|| -> Result<()> {
                mux_send(&mut stream, "Connect", Some(*id))?;
                let result = mux_result(&mut stream, r, 2)?;
                if result != 0 {
                    // Repeated closed-port probes must not exhaust ephemeral ports.
                    let _ = socket2::SockRef::from(&stream).set_linger(Some(Duration::ZERO));
                    bail!("iPhone USB tunnel unavailable (usbmux result {result}). Unlock and trust this PC, then open Phomic's USB tab");
                }
                let session = hello(&mut stream, r, true)?;
                while !r.stopped() {
                    let deadline = Instant::now() + Duration::from_secs(6);
                    let first = byte(&mut stream, r, deadline)?;
                    if first == b'P' {
                        let mut frame = [0; 972];
                        frame[0] = first;
                        read_frame(&mut stream, r, &mut frame[1..], deadline)?;
                        r.emit(pcm_packet(&frame, session)?);
                    } else {
                        let message = line(&mut stream, r, first, deadline)?;
                        if !control(&mut stream, r, message)? {
                            break;
                        }
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                r.status.lock().unwrap().error = Some(format!("{error:#}"));
            }
            r.state("waiting_for_phomic");
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    fn test_receiver() -> (
        Receiver,
        tokio::sync::mpsc::Receiver<pocketmic_audio::playout::Packet>,
    ) {
        let (tx, rx) = tokio::sync::mpsc::channel(12);
        (
            Receiver {
                status: std::sync::Arc::new(std::sync::Mutex::new(super::super::Status::default())),
                stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                silent: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
                packets: tx,
                name: "test".into(),
                pc_id: "1234ABCD".into(),
                code: "2819".into(),
            },
            rx,
        )
    }
    fn accept_test(listener: &TcpListener) -> Result<TcpStream> {
        listener.set_nonblocking(true)?;
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    socket(&stream)?;
                    return Ok(stream);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
    fn mux_reply(stream: &mut TcpStream, tag: u32, number: u64) -> Result<()> {
        let body = format!("<plist><dict><key>MessageType</key><string>Result</string><key>Number</key><integer>{number}</integer></dict></plist>");
        for n in [body.len() as u32 + 16, 1, 8, tag] {
            stream.write_all(&n.to_le_bytes())?;
        }
        stream.write_all(body.as_bytes())?;
        Ok(())
    }
    #[test]
    fn usbmux_requires_successful_matching_listen_ack() -> Result<()> {
        for (tag, number) in [(1, 1), (2, 0)] {
            let listener = TcpListener::bind("127.0.0.1:0")?;
            let address = listener.local_addr()?.to_string();
            let (r, _rx) = test_receiver();
            let fake = r.clone();
            let server = std::thread::spawn(move || -> Result<()> {
                let mut stream = accept_test(&listener)?;
                mux_read(&mut stream, &fake)?;
                mux_reply(&mut stream, tag, number)
            });
            assert!(usb_at(&r, &address).is_err());
            assert_ne!(r.status.lock().unwrap().state, "connected");
            assert!(r.silent.load(Ordering::Acquire));
            server.join().unwrap()?;
        }
        Ok(())
    }
    #[test]
    fn usbmux_tunnel_carries_interleaved_control_and_pcm() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?.to_string();
        let (r, mut rx) = test_receiver();
        let fake = r.clone();
        let server = std::thread::spawn(move || -> Result<()> {
            let mut listen = accept_test(&listener)?;
            let request = mux_read(&mut listen, &fake)?;
            assert_eq!(
                request.as_dictionary().unwrap()["MessageType"].as_string(),
                Some("Listen")
            );
            mux_reply(&mut listen, 1, 0)?;
            let event=plist::Value::from_reader_xml(b"<plist><dict><key>MessageType</key><string>Attached</string><key>DeviceID</key><integer>7</integer><key>Properties</key><dict><key>ConnectionType</key><string>USB</string></dict></dict></plist>".as_slice())?;
            let mut body = Vec::new();
            event.to_writer_xml(&mut body)?;
            for value in [body.len() as u32 + 16, 1, 8, 1] {
                listen.write_all(&value.to_le_bytes())?;
            }
            listen.write_all(&body)?;
            // Phomic may not be open yet. A refused port must not end discovery.
            let mut refused = accept_test(&listener)?;
            mux_read(&mut refused, &fake)?;
            mux_reply(&mut refused, 2, 3)?;
            drop(refused);
            for sample in [16384i16, 8192] {
                let mut tunnel = accept_test(&listener)?;
                let connect = mux_read(&mut tunnel, &fake)?;
                assert_eq!(
                    connect.as_dictionary().unwrap()["PortNumber"].as_unsigned_integer(),
                    Some(50505u16.to_be() as u64)
                );
                mux_reply(&mut tunnel, 2, 0)?;
                send(
                    &mut tunnel,
                    json!({"type":"hello","version":1,"name":"USB test","sampleRate":48000,"channels":1,"frameSamples":480}),
                )?;
                let deadline = Instant::now() + Duration::from_secs(2);
                let first = byte(&mut tunnel, &fake, deadline)?;
                let welcome = line(&mut tunnel, &fake, first, deadline)?;
                assert_eq!(welcome["transport"], "usb");
                assert!(welcome.get("udpPort").is_none());
                let mut pcm = [0; 972];
                pcm[..4].copy_from_slice(b"PHMC");
                pcm[4..8]
                    .copy_from_slice(&(welcome["session"].as_u64().unwrap() as u32).to_le_bytes());
                pcm[12..14].copy_from_slice(&sample.to_le_bytes());
                tunnel.write_all(&pcm[..17])?;
                std::thread::sleep(Duration::from_millis(10));
                tunnel.write_all(&pcm[17..])?;
                send(&mut tunnel, json!({"type":"mute","muted":true}))?;
                send(&mut tunnel, json!({"type":"ping","id":7}))?;
                let deadline = Instant::now() + Duration::from_secs(2);
                let first = byte(&mut tunnel, &fake, deadline)?;
                assert_eq!(line(&mut tunnel, &fake, first, deadline)?["type"], "pong");
                assert!(fake.silent.load(Ordering::Acquire));
                send(&mut tunnel, json!({"type":"mute","muted":false}))?;
                send(&mut tunnel, json!({"type":"ping","id":8}))?;
                let first = byte(&mut tunnel, &fake, deadline)?;
                assert_eq!(line(&mut tunnel, &fake, first, deadline)?["id"], 8);
                assert!(!fake.silent.load(Ordering::Acquire));
                // Dropping the tunnel emulates cable loss; discovery stays alive.
            }
            fake.stop.store(true, Ordering::Release);
            Ok(())
        });
        let result = usb_at(&r, &address);
        r.stop.store(true, Ordering::Release);
        server.join().unwrap()?;
        result?;
        assert_eq!(rx.try_recv()?.pcm.unwrap()[0], 0.5);
        assert_eq!(rx.try_recv()?.pcm.unwrap()[0], 0.25);
        Ok(())
    }
    #[test]
    fn wifi_handshake_and_pcm_reach_the_existing_audio_channel() -> Result<()> {
        let (tx, mut rx) = tokio::sync::mpsc::channel(12);
        let r = Receiver::start(
            "wifi",
            "PocketMic test".into(),
            "1234ABCD".into(),
            "2819".into(),
            tx,
        )?;
        struct Stop(Receiver);
        impl Drop for Stop {
            fn drop(&mut self) {
                self.0.stop.store(true, Ordering::Release);
            }
        }
        let _cleanup = Stop(r.clone());
        for _ in 0..40 {
            if r.status.lock().unwrap().state == "listening" {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        anyhow::ensure!(
            r.status.lock().unwrap().error.is_none(),
            "Wi-Fi listener unavailable"
        );
        let mut stream = TcpStream::connect("127.0.0.1:50505")?;
        socket(&stream)?;
        send(
            &mut stream,
            json!({"type":"hello","version":1,"name":"test sender","sampleRate":48000,"channels":1,"frameSamples":480,"code":"2819"}),
        )?;
        let deadline = Instant::now() + Duration::from_secs(2);
        let first = byte(&mut stream, &r, deadline)?;
        let welcome = line(&mut stream, &r, first, deadline)?;
        anyhow::ensure!(welcome["type"] == "welcome");
        let mut packet = [0; 972];
        packet[..4].copy_from_slice(b"PHMC");
        packet[4..8].copy_from_slice(
            &(welcome["session"].as_u64().context("session")? as u32).to_le_bytes(),
        );
        packet[12..14].copy_from_slice(&16384i16.to_le_bytes());
        let udp = UdpSocket::bind("127.0.0.1:0")?;
        udp.send_to(&packet, "127.0.0.1:50505")?;
        for _ in 0..40 {
            if let Ok(packet) = rx.try_recv() {
                assert_eq!(packet.pcm.unwrap()[0], 0.5);
                send(&mut stream, json!({"type":"bye"}))?;
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        bail!("PCM did not reach PocketMic's audio input")
    }
}
