// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Only the interface's own strings are rebranded. Locale keys, interpolated
// user data, repository/package identifiers, changelogs and legal documents
// are not rewritten. This runs when packing locales, not on every draw.

use std::borrow::Cow;

pub(crate) fn interface_text<'a>(key: &str, text: &'a str, preview: bool) -> Cow<'a, str> {
    // This describes the upstream's real NixOS module and command, not an
    // Aevra package. Keep its actual name and identifiers when referring to it.
    if text == "\u{1}" || key == "settings.service_from_config" {
        return Cow::Borrowed(text);
    }

    // Preview updates are disabled. Never rewrite upstream installer/security
    // instructions as if they applied to a new distribution.
    if preview {
        match key {
            "update.admin_reinstall" => {
                return Cow::Borrowed("Automatic updates are disabled in this portable preview.");
            }
            "update.rolled_back" => {
                return Cow::Borrowed(
                    "The new version could not start; this copy remains active. (%{error})",
                );
            }
            _ => {}
        }
    }

    if !text.contains("Arke") && !(preview && text.contains("arke.exe")) {
        return Cow::Borrowed(text);
    }
    let mut branded = text.replace("Arke", "Aevra");
    if preview {
        branded = branded.replace("arke.exe", "Aevra.exe");
        if key == "settings.portable" {
            branded = branded.replace(" data ", " aevra-data ");
        }
    }
    Cow::Owned(branded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brands_compounds_and_leaves_substitutions_intact() {
        assert_eq!(
            interface_text("onboarding.welcome", "Welcome to Arke", true),
            "Welcome to Aevra"
        );
        assert_eq!(
            interface_text("update.desc", "Arke의 현재 버전: %{version}", true),
            "Aevra의 현재 버전: %{version}"
        );
        assert_eq!(
            interface_text("net.key_changed_body", "%{host}: Arke's key changed.", true),
            "%{host}: Aevra's key changed."
        );
    }

    #[test]
    fn preview_names_its_real_paths_without_inventing_packages() {
        assert_eq!(
            interface_text(
                "settings.portable",
                "Everything stays in the data folder next to arke.exe",
                true
            ),
            "Everything stays in the aevra-data folder next to Aevra.exe"
        );
        let upstream = "Arke's NixOS module: github:Koimsurai/arke-packages";
        assert_eq!(
            interface_text("settings.service_from_config", upstream, true),
            upstream
        );
    }

    #[test]
    fn preview_does_not_advertise_upstream_auto_update_or_security_instructions() {
        assert_eq!(
            interface_text("update.admin_reinstall", "Reinstall Arke to update.", true),
            "Automatic updates are disabled in this portable preview."
        );
        assert_eq!(
            interface_text(
                "update.rolled_back",
                "Allow arke.exe in your antivirus. (%{error})",
                true
            ),
            "The new version could not start; this copy remains active. (%{error})"
        );
    }

    #[test]
    fn non_brand_strings_are_borrowed() {
        assert!(matches!(
            interface_text("menu.open", "Open", true),
            Cow::Borrowed("Open")
        ));
    }
}
