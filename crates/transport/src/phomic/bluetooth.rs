use super::Receiver;
use anyhow::{bail, Context, Result};
use futures_executor::block_on;
use pocketmic_audio::playout::Packet;
use serde_json::{json, Value};
use std::future::IntoFuture;
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};
use windows::{
    core::GUID,
    Devices::Bluetooth::GenericAttributeProfile::*,
    Devices::Bluetooth::{BluetoothAdapter, BluetoothError},
    Foundation::TypedEventHandler,
    Storage::Streams::{DataReader, DataWriter},
};

fn notify(control: &GattLocalCharacteristic, id: &str, value: Value) -> Result<bool> {
    for client in control.SubscribedClients()? {
        if client.Session()?.DeviceId()?.Id()? == id {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&serde_json::to_vec(&value)?)?;
            block_on(
                control
                    .NotifyValueForSubscribedClientAsync(&writer.DetachBuffer()?, &client)?
                    .into_future(),
            )?;
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn run(r: &Receiver) -> Result<()> {
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
    // This worker owns its COM apartment and tears it down after all WinRT objects.
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }
    let _apartment = Apartment;
    let adapter = block_on(BluetoothAdapter::GetDefaultAsync()?.into_future())?;
    if !adapter.IsPeripheralRoleSupported()? {
        bail!("This Bluetooth adapter does not support the GATT peripheral role");
    }
    let uuid = GUID::try_from(format!("8E5A1C61-3B7D-4F62-9A1E-6C2D{}", r.pc_id).as_str())?;
    let result = block_on(GattServiceProvider::CreateAsync(uuid)?.into_future())?;
    if result.Error()? != BluetoothError::Success {
        bail!("Windows could not create the Phomic GATT service");
    }
    let provider = result.ServiceProvider()?;
    let advertisement_error = std::sync::Arc::new(std::sync::Mutex::new(None));
    let error_target = advertisement_error.clone();
    let advertisement_token =
        provider.AdvertisementStatusChanged(&TypedEventHandler::<
            GattServiceProvider,
            GattServiceProviderAdvertisementStatusChangedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                if args.Status()? == GattServiceProviderAdvertisementStatus::Aborted {
                    *error_target.lock().unwrap() = Some(format!(
                        "Windows Bluetooth advertising failed: {:?}",
                        args.Error()?
                    ));
                }
            }
            Ok(())
        }))?;
    let parameters = GattLocalCharacteristicParameters::new()?;
    parameters.SetCharacteristicProperties(GattCharacteristicProperties::WriteWithoutResponse)?;
    parameters.SetWriteProtectionLevel(GattProtectionLevel::Plain)?;
    let audio = block_on(
        provider
            .Service()?
            .CreateCharacteristicAsync(
                GUID::from_u128(0x8e5a1c513b7d4f629a1e6c2d4b8f0a11),
                &parameters,
            )?
            .into_future(),
    )?
    .Characteristic()?;
    parameters.SetCharacteristicProperties(
        GattCharacteristicProperties::Write | GattCharacteristicProperties::Notify,
    )?;
    parameters.SetReadProtectionLevel(GattProtectionLevel::Plain)?;
    let control = block_on(
        provider
            .Service()?
            .CreateCharacteristicAsync(
                GUID::from_u128(0x8e5a1c523b7d4f629a1e6c2d4b8f0a11),
                &parameters,
            )?
            .into_future(),
    )?
    .Characteristic()?;
    let (send, receive) = sync_channel(64);
    let mut tokens = Vec::new();
    for (characteristic, is_audio) in [(&audio, true), (&control, false)] {
        let queue = send.clone();
        let token = characteristic.WriteRequested(&TypedEventHandler::<
            GattLocalCharacteristic,
            GattWriteRequestedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let deferral = args.GetDeferral()?;
                if let Err(event) = queue.try_send((is_audio, args.clone(), deferral)) {
                    let (std::sync::mpsc::TrySendError::Full(event)
                    | std::sync::mpsc::TrySendError::Disconnected(event)) = event;
                    let _ = event.2.Complete();
                }
            }
            Ok(())
        }))?;
        tokens.push(token);
    }
    let advertising = GattServiceProviderAdvertisingParameters::new()?;
    advertising.SetIsConnectable(true)?;
    advertising.SetIsDiscoverable(true)?;
    provider.StartAdvertisingWithParameters(&advertising)?;
    let outcome = (|| -> Result<()> {
        let advertising_started = Instant::now();
        let mut owner: Option<String> = None;
        let mut pending: Option<(String, Instant)> = None;
        let mut last_audio = Instant::now();
        let mut last_hello = Instant::now() - Duration::from_secs(1);
        r.state("starting");
        while !r.stopped() {
            if provider.AdvertisementStatus()? == GattServiceProviderAdvertisementStatus::Aborted
                && advertising_started.elapsed() > Duration::from_secs(3)
            {
                let reason = advertisement_error
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| {
                        "Windows aborted Bluetooth advertising. Check the adapter and radio".into()
                    });
                bail!(reason);
            }
            if owner.is_none() && pending.is_none() && matches!(provider.AdvertisementStatus()?,GattServiceProviderAdvertisementStatus::Started | GattServiceProviderAdvertisementStatus::StartedWithoutAllAdvertisementData) {r.state("advertising");}
            if let Some((id, deadline)) = pending.as_ref() {
                if notify(
                    &control,
                    id,
                    json!({"type":"welcome","v":2,"name":r.name,"pcId":r.pc_id}),
                )? {
                    owner = Some(id.clone());
                    pending = None;
                    r.state("connected");
                    last_audio = Instant::now();
                } else if Instant::now() > *deadline {
                    pending = None;
                    r.state("advertising");
                }
            }
            if let Some(id) = owner.as_ref() {
                let subscribed = control.SubscribedClients()?.into_iter().any(|c| {
                    c.Session()
                        .and_then(|s| s.DeviceId())
                        .and_then(|d| d.Id())
                        .is_ok_and(|v| v == id.as_str())
                });
                if !subscribed
                    || (!r.status.lock().unwrap().muted
                        && last_audio.elapsed() > Duration::from_secs(10))
                {
                    owner = None;
                    r.state("advertising");
                }
            }
            let Ok((is_audio, args, deferral)) = receive.recv_timeout(Duration::from_millis(30))
            else {
                continue;
            };
            let handled = (|| -> Result<()> {
                let request = block_on(args.GetRequestAsync()?.into_future())?;
                let id = args.Session()?.DeviceId()?.Id()?.to_string();
                let value = request.Value()?;
                let size = value.Length()? as usize;
                if size > 4096 {
                    bail!("Oversized Bluetooth message");
                }
                let mut bytes = vec![0; size];
                DataReader::FromBuffer(&value)?.ReadBytes(&mut bytes)?;
                if request.Option()? == GattWriteOption::WriteWithResponse {
                    request.Respond()?;
                }
                if is_audio {
                    if owner.as_ref() != Some(&id) {
                        return Ok(());
                    }
                    if bytes.len() < 4 || bytes.len() > 1278 {
                        return Ok(());
                    }
                    let pcm = if bytes[0] == 0xb1 {
                        None
                    } else {
                        Some(
                            super::adpcm::decode(&bytes)
                                .context("Invalid Bluetooth codec frame")?,
                        )
                    };
                    let seq = u16::from_le_bytes(bytes[1..3].try_into()?);
                    last_audio = Instant::now();
                    r.emit(Packet {
                        seq,
                        timestamp: (seq as u32).wrapping_mul(480),
                        payload: if pcm.is_none() {
                            bytes[3..].to_vec()
                        } else {
                            Vec::new()
                        },
                        pcm,
                        arrival: Instant::now(),
                    });
                } else {
                    let message: Value = serde_json::from_slice(&bytes)?;
                    match message["type"].as_str() {
                        Some("hello") if message["v"] == 2 => {
                            if last_hello.elapsed() < Duration::from_millis(300) {
                                return Ok(());
                            }
                            last_hello = Instant::now();
                            if message["code"].as_str() != Some(&r.code) {
                                let _ = notify(
                                    &control,
                                    &id,
                                    json!({"type":"error","reason":"pairing","pcId":r.pc_id,"name":r.name,"message":"Wrong pairing code."}),
                                );
                                return Ok(());
                            }
                            if let Some(old) = owner.take() {
                                if old != id {
                                    let _ = notify(&control, &old, json!({"type":"bye"}));
                                }
                            }
                            {
                                let mut s = r.status.lock().unwrap();
                                s.phone = Some(
                                    message["name"]
                                        .as_str()
                                        .unwrap_or("iPhone")
                                        .chars()
                                        .filter(|c| !c.is_control())
                                        .take(36)
                                        .collect(),
                                );
                                s.muted = message["muted"].as_bool().unwrap_or(false);
                            }
                            pending = Some((id, Instant::now() + Duration::from_secs(2)));
                        }
                        Some("state") if owner.as_ref() == Some(&id) => {
                            r.mute(message["muted"].as_bool().unwrap_or(true));
                            last_audio = Instant::now();
                        }
                        Some("bye") if owner.as_ref() == Some(&id) => {
                            owner = None;
                            r.state("advertising");
                        }
                        _ => {}
                    }
                }
                Ok(())
            })();
            let _ = handled;
            let _ = deferral.Complete();
        }
        if let Some(id) = owner {
            let _ = notify(&control, &id, json!({"type":"bye"}));
        }
        Ok(())
    })();
    let _ = provider.StopAdvertising();
    let _ = provider.RemoveAdvertisementStatusChanged(advertisement_token);
    let _ = audio.RemoveWriteRequested(tokens[0]);
    let _ = control.RemoveWriteRequested(tokens[1]);
    for (_, _, deferral) in receive.try_iter() {
        let _ = deferral.Complete();
    }
    outcome.context("Phomic Bluetooth service stopped")
}
