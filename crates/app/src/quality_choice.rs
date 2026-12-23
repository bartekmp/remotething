//! The RDP quality presets as the user sees them.

use remotething_core::Quality;

use crate::i18n::fl;

/// The name of a preset.
pub(crate) fn label(quality: Quality) -> String {
    match quality {
        Quality::Lan => fl!("quality-lan"),
        Quality::Balanced => fl!("quality-balanced"),
        Quality::LowBandwidth => fl!("quality-low-bandwidth"),
    }
}

/// Every preset, best picture first.
pub(crate) const PRESETS: [Quality; 3] = [Quality::Lan, Quality::Balanced, Quality::LowBandwidth];

/// The preset in the form the RDP crate takes.
pub(crate) fn for_session(quality: Quality) -> remotething_rdp::Quality {
    match quality {
        Quality::Lan => remotething_rdp::Quality::Lan,
        Quality::Balanced => remotething_rdp::Quality::Balanced,
        Quality::LowBandwidth => remotething_rdp::Quality::LowBandwidth,
    }
}

/// The preset in the form the VNC crate takes.
pub(crate) fn for_vnc(quality: Quality) -> remotething_vnc::Quality {
    match quality {
        Quality::Lan => remotething_vnc::Quality::Lan,
        Quality::Balanced => remotething_vnc::Quality::Balanced,
        Quality::LowBandwidth => remotething_vnc::Quality::LowBandwidth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_maps_to_its_own() {
        assert_eq!(for_session(Quality::Lan), remotething_rdp::Quality::Lan);
        assert_eq!(
            for_session(Quality::Balanced),
            remotething_rdp::Quality::Balanced
        );
        assert_eq!(
            for_session(Quality::LowBandwidth),
            remotething_rdp::Quality::LowBandwidth
        );
    }

    #[test]
    fn every_preset_maps_to_its_own_for_vnc() {
        assert_eq!(for_vnc(Quality::Lan), remotething_vnc::Quality::Lan);
        assert_eq!(
            for_vnc(Quality::Balanced),
            remotething_vnc::Quality::Balanced
        );
        assert_eq!(
            for_vnc(Quality::LowBandwidth),
            remotething_vnc::Quality::LowBandwidth
        );
    }
}
