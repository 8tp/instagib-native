//! The outputs to choose from, by the names the system has for them.

use cpal::Device;
use cpal::traits::{DeviceTrait, HostTrait};

/// Every output there is now. Asks the system about each one, so only from the thread that
/// keeps the sound open.
fn all() -> Vec<(String, Device)> {
    let Ok(devices) = cpal::default_host().output_devices() else { return Vec::new() };
    let named = devices.filter_map(|d| Some((d.description().ok()?.name().trim().to_owned(), d)));
    let (mut names, devices): (Vec<String>, Vec<Device>) = named.unzip();
    tell_apart(&mut names);
    names.into_iter().zip(devices).filter(|(name, _)| !name.is_empty()).collect()
}

pub(crate) fn names() -> Vec<String> {
    all().into_iter().map(|(name, _)| name).collect()
}

pub(crate) fn find(name: &str) -> Option<Device> {
    all().into_iter().find(|(n, _)| n == name).map(|(_, device)| device)
}

/// Two headsets of one kind have one name. The later ones get a number, or none at all where the
/// system lists one card many times over.
fn tell_apart(names: &mut [String]) {
    let all = names.to_vec();
    for (i, name) in names.iter_mut().enumerate() {
        let nth = all[..i].iter().filter(|n| *n == name).count() + 1;
        if nth > 1 {
            *name = if cfg!(target_os = "linux") { String::new() } else { format!("{name} ({nth})") };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_outputs_have_one_name() {
        let mut names = ["Headset", "Speakers", "Headset", "Headset"].map(String::from);
        tell_apart(&mut names);
        let [second, third] = if cfg!(target_os = "linux") { [""; 2] } else { ["Headset (2)", "Headset (3)"] };
        assert_eq!(names, ["Headset", "Speakers", second, third]);
    }
}
