//! Pairing: which DDC/CI display belongs to which screen (REQ-MON-003,
//! D-2.4). No I/O: the engine hands in what Plasma and libddcutil found and
//! the remembered pairings, and gets back each screen's pairing with the
//! rule that made it.

use std::collections::BTreeMap;

use crate::settings::PairingMemory;

/// What pairing needs to know about a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenId {
    /// Plasma's output name (`DP-2`).
    pub output: String,
    /// `edid::hash` of the EDID's base block; empty when Plasma gave none.
    pub edid_hash: String,
    /// A laptop panel, which never takes part in pairing.
    pub is_panel: bool,
}

/// What pairing needs to know about a DDC/CI display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayId {
    /// The `N` of `/dev/i2c-N`.
    pub bus: u32,
    /// `edid::hash` of the EDID's base block; empty when there was none.
    pub edid_hash: String,
    /// The output name libddcutil found by bus number (never one it guessed
    /// from the EDID).
    pub connector: Option<String>,
    /// The display answered a read of `0x10` at detection.
    pub usable: bool,
}

/// The rule that decided a screen's pairing (AC-MON-003.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The user's choice in Settings → Monitors (AC-MON-003.1).
    UserChoice,
    /// An automatic pairing remembered from an earlier detection
    /// (AC-MON-003.2).
    Remembered,
    /// The display's connector names the screen (AC-MON-003.3).
    Connector,
    /// The only screen and display with this EDID (AC-MON-003.4).
    Edid,
    /// Screens by output name with displays by bus (AC-MON-003.5).
    Order,
    /// A laptop panel (AC-MON-003.6).
    Panel,
    /// No display was left for the screen.
    Unpaired,
}

impl Rule {
    /// The rule's name in the log.
    pub fn as_str(self) -> &'static str {
        match self {
            Rule::UserChoice => "user-choice",
            Rule::Remembered => "remembered",
            Rule::Connector => "connector",
            Rule::Edid => "edid",
            Rule::Order => "order",
            Rule::Panel => "panel",
            Rule::Unpaired => "unpaired",
        }
    }
}

/// One screen's pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    pub output: String,
    /// The display the rule landed on, usable or not; `None` when the screen
    /// has no display (a panel, nothing left, or the user's "None").
    pub bus: Option<u32>,
    pub rule: Rule,
    /// The display answers DDC/CI, so the screen is a DDC/CI screen. A
    /// pairing with an unusable display leaves the screen software, and the
    /// display goes to no other screen (AC-MON-003.6).
    pub usable: bool,
}

impl Pairing {
    /// The bus of the display that drives the screen: only a usable one.
    pub fn ddc_bus(&self) -> Option<u32> {
        self.bus.filter(|_| self.usable)
    }
}

/// Pairs screens with displays by the rules of REQ-MON-003, in order:
/// the user's choice, the remembered pairing, the connector, the EDID and
/// the order. Returns one pairing per screen, in the screens' order.
pub fn pair(screens: &[ScreenId], displays: &[DisplayId], memory: &BTreeMap<String, PairingMemory>) -> Vec<Pairing> {
    let mut result: Vec<Option<Pairing>> = screens
        .iter()
        .map(|s| s.is_panel.then(|| Pairing { output: s.output.clone(), bus: None, rule: Rule::Panel, usable: false }))
        .collect();
    let mut taken = vec![false; displays.len()];

    let give = |result: &mut Vec<Option<Pairing>>, taken: &mut Vec<bool>, s: usize, d: Option<usize>, rule| {
        if let Some(d) = d {
            taken[d] = true;
        }
        result[s] = Some(Pairing {
            output: screens[s].output.clone(),
            bus: d.map(|d| displays[d].bus),
            rule,
            usable: d.is_some_and(|d| displays[d].usable),
        });
    };

    // Rules 1 and 2: the user's choices, then the remembered pairings.
    for (by_user_pass, rule) in [(true, Rule::UserChoice), (false, Rule::Remembered)] {
        for s in 0..screens.len() {
            if result[s].is_some() {
                continue;
            }
            match memory.get(&screens[s].output) {
                Some(PairingMemory::NoDisplay) if by_user_pass => give(&mut result, &mut taken, s, None, rule),
                Some(PairingMemory::Display { bus, edid_hash, by_user }) if *by_user == by_user_pass => {
                    let found = (0..displays.len())
                        .find(|&d| !taken[d] && displays[d].bus == *bus && displays[d].edid_hash == *edid_hash);
                    if found.is_some() {
                        give(&mut result, &mut taken, s, found, rule);
                    }
                }
                _ => {}
            }
        }
    }

    // A display that evidence ties to a screen taking no display (a laptop
    // panel, or the user's "None") goes to no other screen: its unique
    // bus-found connector, or an EDID only it and that screen have
    // (AC-MON-001.3, AC-MON-003.1; plan's call).
    let takes_no_display = |s: &ScreenId| s.is_panel || memory.get(&s.output) == Some(&PairingMemory::NoDisplay);
    for (d, taken) in taken.iter_mut().enumerate() {
        *taken = *taken || owner(screens, displays, d).is_some_and(|s| takes_no_display(&screens[s]));
    }

    // Rule 3: the connector, when no other display found reports it.
    for d in 0..displays.len() {
        let Some(connector) = &displays[d].connector else { continue };
        if taken[d] || displays.iter().filter(|o| o.connector.as_ref() == Some(connector)).count() != 1 {
            continue;
        }
        let named: Vec<usize> =
            (0..screens.len()).filter(|&s| result[s].is_none() && screens[s].output == *connector).collect();
        if let [s] = named[..] {
            give(&mut result, &mut taken, s, Some(d), Rule::Connector);
        }
    }

    // Rule 4: an EDID only one remaining screen and one remaining display have.
    for d in 0..displays.len() {
        let hash = &displays[d].edid_hash;
        if taken[d] || hash.is_empty() {
            continue;
        }
        let same_displays = (0..displays.len()).filter(|&o| !taken[o] && displays[o].edid_hash == *hash).count();
        let same_screens: Vec<usize> =
            (0..screens.len()).filter(|&s| result[s].is_none() && screens[s].edid_hash == *hash).collect();
        if let (1, [s]) = (same_displays, &same_screens[..]) {
            give(&mut result, &mut taken, *s, Some(d), Rule::Edid);
        }
    }

    // Rule 5: remaining screens by output name with remaining displays by bus.
    let mut left_screens: Vec<usize> = (0..screens.len()).filter(|&s| result[s].is_none()).collect();
    left_screens.sort_by(|&a, &b| screens[a].output.cmp(&screens[b].output));
    let mut left_displays: Vec<usize> = (0..displays.len()).filter(|&d| !taken[d]).collect();
    left_displays.sort_by_key(|&d| displays[d].bus);
    for (&s, &d) in left_screens.iter().zip(&left_displays) {
        give(&mut result, &mut taken, s, Some(d), Rule::Order);
    }

    result
        .into_iter()
        .zip(screens)
        .map(|(p, s)| p.unwrap_or(Pairing { output: s.output.clone(), bus: None, rule: Rule::Unpaired, usable: false }))
        .collect()
}

/// The screen the evidence names as display `d`'s, among all screens and
/// displays found: the one its connector names, when no other display
/// reports that connector; else the one sharing its EDID, when no other
/// screen or display has it.
fn owner(screens: &[ScreenId], displays: &[DisplayId], d: usize) -> Option<usize> {
    let display = &displays[d];
    if let Some(connector) = &display.connector
        && displays.iter().filter(|o| o.connector.as_ref() == Some(connector)).count() == 1
        && let Some(s) = screens.iter().position(|s| s.output == *connector)
    {
        return Some(s);
    }
    let hash = &display.edid_hash;
    let same_screens: Vec<usize> = (0..screens.len()).filter(|&s| screens[s].edid_hash == *hash).collect();
    match same_screens[..] {
        [s] if !hash.is_empty() && displays.iter().filter(|o| o.edid_hash == *hash).count() == 1 => Some(s),
        _ => None,
    }
}

/// The memory to save for a pairing (AC-MON-003.8): the display's bus and
/// EDID hash, `by_user` kept from the user's choice, or the user's "None".
/// `None` when there is nothing to remember (a panel, or no display left),
/// or when the old memory is the user's choice and the rules paired the
/// screen otherwise (its display is missing): the old memory is kept.
pub fn memory_for(p: &Pairing, displays: &[DisplayId], old: Option<&PairingMemory>) -> Option<PairingMemory> {
    let chosen_by_user = matches!(old, Some(PairingMemory::NoDisplay | PairingMemory::Display { by_user: true, .. }));
    match (p.rule, p.bus) {
        (Rule::Panel | Rule::Unpaired, _) => None,
        // Only another choice of the user's replaces theirs.
        (rule, _) if chosen_by_user && rule != Rule::UserChoice => None,
        (Rule::UserChoice, None) => Some(PairingMemory::NoDisplay),
        (_, None) => None,
        (rule, Some(bus)) => {
            let display = displays.iter().find(|d| d.bus == bus)?;
            let by_user = rule == Rule::UserChoice;
            Some(PairingMemory::Display { bus, edid_hash: display.edid_hash.clone(), by_user })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(output: &str, hash: &str) -> ScreenId {
        ScreenId { output: output.into(), edid_hash: hash.into(), is_panel: false }
    }

    fn display(bus: u32, hash: &str, connector: Option<&str>, usable: bool) -> DisplayId {
        DisplayId { bus, edid_hash: hash.into(), connector: connector.map(Into::into), usable }
    }

    fn remembered(output: &str, bus: u32, hash: &str, by_user: bool) -> (String, PairingMemory) {
        (output.into(), PairingMemory::Display { bus, edid_hash: hash.into(), by_user })
    }

    /// `(output, bus, rule)` of each pairing, in the screens' order.
    fn summary(pairings: &[Pairing]) -> Vec<(&str, Option<u32>, Rule)> {
        pairings.iter().map(|p| (p.output.as_str(), p.ddc_bus(), p.rule)).collect()
    }

    fn owner_displays() -> Vec<DisplayId> {
        vec![display(8, "h", Some("DP-2"), true), display(9, "h", Some("DP-2"), true)]
    }

    #[test]
    fn owner_two_identical_monitors() {
        // libddcutil found `DP-2` only by EDID on the owner's machine, so
        // `connector` is `None` there; both claiming `DP-2` must not pair
        // by connector either.
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let pairings = pair(&screens, &owner_displays(), &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-2", Some(8), Rule::Order), ("DP-3", Some(9), Rule::Order)]);
        let none = [display(8, "h", None, true), display(9, "h", None, true)];
        assert_eq!(summary(&pair(&screens, &none, &BTreeMap::new())), summary(&pairings));
    }

    #[test]
    fn ac_mon_003_1_user_choice_wins() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        // The user's choice wins over the other screen's remembered pairing
        // with the same display.
        let memory = BTreeMap::from([remembered("DP-2", 9, "h", true), remembered("DP-3", 9, "h", false)]);
        let pairings = pair(&screens, &owner_displays(), &memory);
        assert_eq!(summary(&pairings), [("DP-2", Some(9), Rule::UserChoice), ("DP-3", Some(8), Rule::Edid)]);
    }

    #[test]
    fn ac_mon_003_2_remembered_before_rules() {
        let screens = [screen("DP-2", "a"), screen("DP-3", "b")];
        // The connector and EDID rules would pair DP-2 with 8; memory says 9.
        let displays = [display(8, "a", Some("DP-2"), true), display(9, "b", Some("DP-3"), true)];
        let memory = BTreeMap::from([remembered("DP-2", 9, "b", false)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", Some(9), Rule::Remembered), ("DP-3", Some(8), Rule::Order)]);
    }

    #[test]
    fn ac_mon_003_3_connector_unique() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let displays = [display(8, "h", Some("DP-3"), true), display(9, "h", Some("DP-2"), true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-2", Some(9), Rule::Connector), ("DP-3", Some(8), Rule::Connector)]);
    }

    #[test]
    fn ac_mon_003_3_unusable_display_still_blocks_connector() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let displays = [display(8, "h", Some("DP-2"), false), display(9, "h", Some("DP-2"), true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-2", None, Rule::Order), ("DP-3", Some(9), Rule::Order)]);
        assert_eq!(pairings[0].bus, Some(8));
        assert!(!pairings[0].usable);
    }

    #[test]
    fn ac_mon_003_4_unique_edid() {
        let screens = [screen("DP-2", "a"), screen("DP-3", "b")];
        let displays = [display(8, "b", None, true), display(9, "a", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-2", Some(9), Rule::Edid), ("DP-3", Some(8), Rule::Edid)]);
    }

    #[test]
    fn empty_edid_never_pairs_by_edid() {
        let screens = [screen("DP-3", ""), screen("DP-2", "")];
        let displays = [display(9, "", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-3", None, Rule::Unpaired), ("DP-2", Some(9), Rule::Order)]);
    }

    #[test]
    fn ac_mon_003_5_order_by_name_and_bus() {
        let screens = [screen("HDMI-A-1", "h"), screen("DP-2", "h")];
        let displays = [display(9, "h", None, true), display(4, "h", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("HDMI-A-1", Some(9), Rule::Order), ("DP-2", Some(4), Rule::Order)]);
    }

    #[test]
    fn ac_mon_003_6_extra_screens_are_software() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h"), screen("HDMI-A-1", "h")];
        let displays = [display(8, "h", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(
            summary(&pairings),
            [("DP-2", Some(8), Rule::Order), ("DP-3", None, Rule::Unpaired), ("HDMI-A-1", None, Rule::Unpaired)]
        );
    }

    #[test]
    fn extra_displays_left_unpaired() {
        let screens = [screen("DP-3", "h")];
        let displays = [display(9, "h", None, true), display(8, "h", None, true), display(4, "x", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(summary(&pairings), [("DP-3", Some(4), Rule::Order)]);
    }

    #[test]
    fn ac_mon_001_3_panel_never_paired() {
        let panel = ScreenId { output: "eDP-1".into(), edid_hash: "p".into(), is_panel: true };
        let screens = [panel, screen("DP-2", "h")];
        let displays = [display(3, "p", Some("eDP-1"), true)];
        let memory = BTreeMap::from([remembered("eDP-1", 3, "p", true)]);
        let pairings = pair(&screens, &displays, &memory);
        // The panel's own display goes to no other screen either.
        assert_eq!(summary(&pairings), [("eDP-1", None, Rule::Panel), ("DP-2", None, Rule::Unpaired)]);
        assert_eq!(pairings[0].bus, None);
    }

    #[test]
    fn panel_display_by_edid_goes_to_nobody() {
        let panel = ScreenId { output: "eDP-1".into(), edid_hash: "p".into(), is_panel: true };
        let screens = [panel, screen("DP-1", "h"), screen("HDMI-A-1", "h")];
        let displays = [display(2, "p", None, false), display(5, "h", None, true), display(6, "h", None, true)];
        let pairings = pair(&screens, &displays, &BTreeMap::new());
        assert_eq!(
            summary(&pairings),
            [("eDP-1", None, Rule::Panel), ("DP-1", Some(5), Rule::Order), ("HDMI-A-1", Some(6), Rule::Order)]
        );
    }

    #[test]
    fn user_none_keeps_screen_software() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let displays = [display(8, "h", Some("DP-2"), true)];
        let memory = BTreeMap::from([("DP-2".to_string(), PairingMemory::NoDisplay)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", None, Rule::UserChoice), ("DP-3", None, Rule::Unpaired)]);
    }

    #[test]
    fn user_none_withholds_display_by_edid() {
        let screens = [screen("DP-2", "a"), screen("DP-3", "h")];
        let displays = [display(8, "a", None, true)];
        let memory = BTreeMap::from([("DP-2".to_string(), PairingMemory::NoDisplay)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", None, Rule::UserChoice), ("DP-3", None, Rule::Unpaired)]);
    }

    #[test]
    fn user_choice_beats_withholding() {
        // The user gave DP-2's display to DP-3 and set DP-2 to None.
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let displays = [display(8, "h", Some("DP-2"), true)];
        let memory = BTreeMap::from([("DP-2".to_string(), PairingMemory::NoDisplay), remembered("DP-3", 8, "h", true)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", None, Rule::UserChoice), ("DP-3", Some(8), Rule::UserChoice)]);
    }

    #[test]
    fn stale_memory_is_ignored() {
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        // After a reboot the buses moved from 8, 9 to 10, 11; the memory
        // of bus 8 (and of a right bus with the wrong EDID) is not used.
        let displays = [display(10, "h", None, true), display(11, "h", None, true)];
        let memory = BTreeMap::from([remembered("DP-2", 8, "h", true), remembered("DP-3", 10, "other", false)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", Some(10), Rule::Order), ("DP-3", Some(11), Rule::Order)]);
    }

    #[test]
    fn remembered_unusable_display_stays_paired() {
        // AC-MON-003.8: the memory is used whether the display answers or not.
        let screens = [screen("DP-2", "h"), screen("DP-3", "h")];
        let displays = [display(8, "h", None, true), display(9, "h", None, false)];
        let memory = BTreeMap::from([remembered("DP-2", 9, "h", false)]);
        let pairings = pair(&screens, &displays, &memory);
        assert_eq!(summary(&pairings), [("DP-2", None, Rule::Remembered), ("DP-3", Some(8), Rule::Edid)]);
        assert_eq!(pairings[0].bus, Some(9));
    }

    #[test]
    fn ac_mon_003_8_memory_for_keeps_by_user() {
        let displays = owner_displays();
        let user = PairingMemory::Display { bus: 9, edid_hash: "h".into(), by_user: true };
        let p = |bus, rule| Pairing { output: "DP-2".into(), bus, rule, usable: bus.is_some() };

        assert_eq!(memory_for(&p(Some(9), Rule::UserChoice), &displays, Some(&user)), Some(user.clone()));
        // The user's choice is kept while its display is missing, even when
        // the rules gave the screen another one; only another choice
        // replaces it.
        assert_eq!(memory_for(&p(Some(8), Rule::Order), &displays, Some(&user)), None);
        assert_eq!(memory_for(&p(Some(8), Rule::Edid), &displays, Some(&PairingMemory::NoDisplay)), None);
        let auto = PairingMemory::Display { bus: 9, edid_hash: "h".into(), by_user: false };
        assert_eq!(
            memory_for(&p(Some(8), Rule::Order), &displays, Some(&auto)),
            Some(PairingMemory::Display { bus: 8, edid_hash: "h".into(), by_user: false })
        );
        assert_eq!(
            memory_for(&p(None, Rule::UserChoice), &displays, Some(&PairingMemory::NoDisplay)),
            Some(PairingMemory::NoDisplay)
        );
        // Nothing to remember: the old memory is kept.
        assert_eq!(memory_for(&p(None, Rule::Unpaired), &displays, Some(&user)), None);
        assert_eq!(memory_for(&p(None, Rule::Panel), &displays, None), None);
        // An unusable display is remembered too.
        let unusable = Pairing { output: "DP-2".into(), bus: Some(8), rule: Rule::Order, usable: false };
        assert_eq!(
            memory_for(&unusable, &displays, None),
            Some(PairingMemory::Display { bus: 8, edid_hash: "h".into(), by_user: false })
        );
    }

    #[test]
    fn rule_names() {
        let names: Vec<_> =
            [Rule::UserChoice, Rule::Remembered, Rule::Connector, Rule::Edid, Rule::Order, Rule::Panel, Rule::Unpaired]
                .map(Rule::as_str)
                .into();
        assert_eq!(names, ["user-choice", "remembered", "connector", "edid", "order", "panel", "unpaired"]);
    }
}
