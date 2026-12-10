//! The state document the service sends to the widget (AC-MON-008.3).

use crate::engine::doc::{self, View};
use crate::settings::Settings;

/// The state document before anything is known: no screens, no displays,
/// the default settings.
pub fn empty_state_json() -> String {
    doc::build(&View { settings: &Settings::default(), screens: Vec::new(), displays: &[] }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn empty_state_has_all_top_level_fields() {
        let doc: Value = serde_json::from_str(&empty_state_json()).unwrap();
        assert_eq!(
            doc,
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "differenceMode": "keep-gap",
                "ownKeys": true,
                "plasmaDdcCi": false,
                "allLevel": null,
                "screens": [],
                "displays": [],
            })
        );
    }
}
