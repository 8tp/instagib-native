//! Signs a channel, and opens it again the way every player's app will.

use aim_update::channel::{self, Channel, Envelope, Written};
use aim_update::trust::{PublicKey, Trust};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::Failure;
use crate::keys::Key;

/// Everything but the signature, to be taken to the computer the spare key is on.
pub fn unsigned(written: &Written, key: &PublicKey) -> Result<Vec<u8>, Failure> {
    let payload = serde_json::to_vec(written).map_err(|e| e.to_string())?;
    channel::check(written.clone(), key.id()).map_err(|why| format!("no app would take this channel: {why}"))?;
    write(&Envelope { key_id: key.id(), signature: String::new(), payload: STANDARD.encode(payload) })
}

/// What such a file asks for.
pub fn read(unsigned: &[u8], trust: &Trust) -> Result<Written, Failure> {
    let payload = channel::payload(unsigned).ok_or("this is no file of `sign`")?;
    let written: Written = serde_json::from_slice(&payload).map_err(|e| format!("this is no channel: {e}"))?;
    let is_ours = written.channel == trust.channel_name();
    if is_ours { Ok(written) } else { Err("this is a channel of something else".into()) }
}

/// The finished file. The payload keeps its bytes, so the record knows it again.
pub fn seal(unsigned: &[u8], key: &dyn Key, trust: &Trust) -> Result<(Vec<u8>, Channel), Failure> {
    let mut envelope: Envelope = serde_json::from_slice(unsigned).map_err(|_| "this is no file of `sign`")?;
    let id = key.public().id();
    if envelope.key_id != id {
        return Err(format!("it is made for the key {}, and this one is {id}", envelope.key_id));
    }
    read(unsigned, trust)?;
    let payload = channel::payload(unsigned).unwrap_or_default();
    envelope.signature = STANDARD.encode(key.sign(&channel::signed(&payload))?);
    let bytes = write(&envelope)?;
    let channel = channel::open(&bytes, trust).map_err(|why| format!("no app would take this channel: {why}"))?;
    Ok((bytes, channel))
}

fn write(envelope: &Envelope) -> Result<Vec<u8>, Failure> {
    serde_json::to_vec_pretty(envelope).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use aim_update::channel::{Notes, SCHEMA, WrittenPackage};
    use ed25519_dalek::SigningKey;

    use super::*;

    fn written() -> Written {
        let package = WrittenPackage {
            system: "windows-x64".into(),
            path: "0.0.2-1a2b3c4/Instagib-Arena-0.0.2-1a2b3c4-windows-x64.zip".into(),
            size: 22_732_827,
            sha256: "ab".repeat(32),
            build: "1a2b3c4".into(),
        };
        let notes = Notes { en: vec!["Weapons".into()], ja: Vec::new() };
        let (channel, version, date) = ("test".into(), "0.0.2".into(), "2026-12-25".into());
        let packages = vec![package];
        Written {
            schema: SCHEMA,
            channel,
            serial: 1,
            version,
            date,
            notes,
            share: 10,
            paused: false,
            least: String::new(),
            keys: Vec::new(),
            packages,
        }
    }

    #[test]
    fn what_goes_out_is_what_the_app_reads() {
        let (key, other) = (SigningKey::from_bytes(&[5; 32]), SigningKey::from_bytes(&[6; 32]));
        let trust = Trust::of(vec![key.public()], "http://none");
        let file = unsigned(&written(), &key.public()).unwrap();
        assert!(channel::open(&file, &trust).is_err(), "nobody takes it as it is");
        let (_, channel) = seal(&file, &key, &trust).unwrap();
        assert_eq!((channel.share, channel.notes), (10, written().notes));
        // A mistake of ours, a key it is not made for, and one no app has.
        let wrong = Written { share: 101, ..written() };
        assert!(unsigned(&wrong, &key.public()).unwrap_err().contains("no app would take"));
        assert!(seal(&file, &other, &trust).unwrap_err().contains("made for the key"));
        assert!(seal(&unsigned(&written(), &other.public()).unwrap(), &other, &trust).is_err());
    }

    #[test]
    fn nothing_but_a_channel_is_sealed() {
        let key = SigningKey::from_bytes(&[5; 32]);
        let trust = Trust::of(vec![key.public()], "http://none");
        let of = |payload: &[u8]| {
            let payload = STANDARD.encode(payload);
            write(&Envelope { key_id: key.public().id(), signature: String::new(), payload }).unwrap()
        };
        let foreign = serde_json::to_vec(&Written { channel: "other".into(), ..written() }).unwrap();
        for file in [b"{}".to_vec(), of(b"rm -rf"), of(&foreign)] {
            assert!(seal(&file, &key, &trust).is_err());
        }
    }
}
