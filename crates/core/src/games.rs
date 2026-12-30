//! Finds the running game from process names, natively or under Proton.

use std::ffi::OsStr;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
    /// Id in Steam's store.
    pub steam: Option<u32>,
    /// Lowercase, without `.exe`.
    processes: &'static [&'static str],
    /// Asetek's presets: name, and key in the file name.
    /// Several: the choice depends on the car.
    pub presets: &'static [(&'static str, &'static str)],
}

impl Game {
    /// The name of one of the presets, if there is one of this name.
    pub fn preset(&self, name: &str) -> Option<&'static str> {
        self.presets.iter().map(|p| p.0).find(|p| *p == name)
    }
}

macro_rules! games {
    ($($id:literal, $name:literal, $steam:expr, [$($process:literal),+], [$($preset:expr),*];)+) => {
        pub const GAMES: &[Game] = &[$(Game {
            id: $id,
            name: $name,
            steam: $steam,
            processes: &[$($process),+],
            presets: &[$($preset),*],
        }),+];
    };
}

games! {
    "ac", "Assetto Corsa", Some(244_210), ["acs", "acs_x86", "acs_pro", "ac_pro"], [("Assetto Corsa", "AC")];
    "acc", "Assetto Corsa Competizione", Some(805_550), ["acc", "ac2-win64-shipping"], [("AC Competizione", "ACC")];
    "ac-evo", "Assetto Corsa EVO", Some(3_058_630), ["assettocorsaevo"], [("AC EVO", "AC_EVO")];
    "ac-rally", "Assetto Corsa Rally", Some(3_917_090), ["acr"], [("AC Rally", "AC_Rally")];
    "ams2", "Automobilista 2", Some(1_066_890), ["ams2", "ams2avx"], [("Automobilista 2", "AMS2")];
    "ats", "American Truck Simulator", Some(270_880), ["amtrucks"], [];
    "beamng", "BeamNG.drive", Some(284_160), ["beamng.drive", "beamng.drive.x64"], [("BeamNG", "BeamNG")];
    "dirt-rally", "DiRT Rally", Some(310_560), ["drt"], [];
    "dirt-rally-2", "DiRT Rally 2.0", Some(690_790), ["dirtrally2"], [];
    "ets2", "Euro Truck Simulator 2", Some(227_300), ["eurotrucks2"], [];
    "f1-23", "F1 23", Some(2_108_330), ["f1_23"], [("F1 23", "F1_23")];
    "f1-24", "F1 24", Some(2_488_620), ["f1_24"], [("F1 24", "F1_24")];
    "f1-25", "F1 25", Some(3_059_520), ["f1_25"], [("F1 25", "F1_25")];
    "iracing", "iRacing", Some(266_410), ["iracingsim64dx11", "iracingsim64dx12"], [
        ("iRacing - GT", "iRacing_GT"), ("iRacing - Formula", "iRacing_Formula"), ("iRacing - Prototype", "iRacing_Prototype"),
        ("iRacing - Oval", "iRacing_Oval"), ("iRacing - Dirt", "iRacing_Dirt"), ("iRacing - Dirt Oval", "iRacing_Dirt_Oval")
    ];
    "lmu", "Le Mans Ultimate", Some(2_399_420), ["le mans ultimate"], [("Le Mans Ultimate", "LMU")];
    "pmr", "Project Motor Racing", Some(299_970), ["projectmotorracing", "projectmotorracinggame"], [("Project Motor Racing", "PMR")];
    "raceroom", "RaceRoom Racing Experience", Some(211_500), ["rrre", "rrre32", "rrre64"], [("RaceRoom Racing Experience", "RaceRoom")];
    "rbr", "Richard Burns Rally", None, ["richardburnsrally_sse", "richardburnsrally_nosse"], [("Richard Burns Rally", "Richard_Burns_Rally")];
    "rfactor2", "rFactor 2", Some(365_960), ["rfactor2"], [("rFactor 2", "rFactor2")];
    "wrc", "EA SPORTS WRC", Some(1_849_250), ["wrc"], [("WRC", "WRC")];
}

pub fn by_id(id: &str) -> Option<&'static Game> {
    GAMES.iter().find(|g| g.id == id)
}

fn by_process(process: &str) -> Option<&'static Game> {
    // Proton shows Windows paths, on Linux too.
    let name = process.rsplit(['/', '\\']).next()?.to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    GAMES.iter().find(|g| g.processes.contains(&name))
}

pub struct Detector(System);

impl Default for Detector {
    fn default() -> Self {
        Self(System::new())
    }
}

impl Detector {
    pub fn running(&mut self) -> Option<&'static Game> {
        // Linux truncates process names to 15 characters: the command line has it whole.
        let what = ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet);
        self.0
            .refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        self.0
            .processes()
            .values()
            .filter_map(|p| {
                let argv0 = p.cmd().first().map(|a| a.as_os_str());
                [Some(p.name()), argv0]
                    .into_iter()
                    .flatten()
                    .filter_map(OsStr::to_str)
                    .find_map(by_process)
            })
            // Stable choice if two games run at once.
            .min_by_key(|g| g.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_windows_and_proton_names() {
        let id = |p| by_process(p).map(|g| g.id);
        assert_eq!(id("AMS2AVX.exe"), Some("ams2"));
        assert_eq!(id("BeamNG.drive.x64.exe"), Some("beamng"));
        assert_eq!(
            id(r"Z:\games\Le Mans Ultimate\Le Mans Ultimate.exe"),
            Some("lmu")
        );
        assert_eq!(id("/usr/games/eurotrucks2"), Some("ets2"));
        assert_eq!(id("AssettoCorsa.exe"), None); // launcher, not the game
        assert_eq!(id("explorer.exe"), None);
    }
}
