//! CS 1.6 firearm slots for per-weapon Aimbot and RCS configuration.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum WeaponSlot {
    Global = 0,
    Ak47 = 1,
    M4a1 = 2,
    Awp = 3,
    Deagle = 4,
    Usp = 5,
    Glock = 6,
    Famas = 7,
    Galil = 8,
    Aug = 9,
    Sg552 = 10,
    Scout = 11,
    Mp5 = 12,
    P90 = 13,
    Ump45 = 14,
    Mac10 = 15,
    Tmp = 16,
    M3 = 17,
    Xm1014 = 18,
    M249 = 19,
    P228 = 20,
    FiveSeven = 21,
    Elite = 22,
    G3sg1 = 23,
    Sg550 = 24,
}

impl WeaponSlot {
    pub const COUNT: usize = 25;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Global,
        Self::Ak47,
        Self::M4a1,
        Self::Awp,
        Self::Deagle,
        Self::Usp,
        Self::Glock,
        Self::Famas,
        Self::Galil,
        Self::Aug,
        Self::Sg552,
        Self::Scout,
        Self::Mp5,
        Self::P90,
        Self::Ump45,
        Self::Mac10,
        Self::Tmp,
        Self::M3,
        Self::Xm1014,
        Self::M249,
        Self::P228,
        Self::FiveSeven,
        Self::Elite,
        Self::G3sg1,
        Self::Sg550,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Ak47 => "AK-47",
            Self::M4a1 => "M4A1",
            Self::Awp => "AWP",
            Self::Deagle => "Deagle",
            Self::Usp => "USP",
            Self::Glock => "Glock-18",
            Self::Famas => "FAMAS",
            Self::Galil => "Galil",
            Self::Aug => "AUG",
            Self::Sg552 => "SG552",
            Self::Scout => "Scout",
            Self::Mp5 => "MP5",
            Self::P90 => "P90",
            Self::Ump45 => "UMP-45",
            Self::Mac10 => "MAC-10",
            Self::Tmp => "TMP",
            Self::M3 => "M3",
            Self::Xm1014 => "XM1014",
            Self::M249 => "M249",
            Self::P228 => "P228",
            Self::FiveSeven => "Five-SeveN",
            Self::Elite => "Dual Elites",
            Self::G3sg1 => "G3SG1",
            Self::Sg550 => "SG550",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Ak47 => "ak47",
            Self::M4a1 => "m4a1",
            Self::Awp => "awp",
            Self::Deagle => "deagle",
            Self::Usp => "usp",
            Self::Glock => "glock",
            Self::Famas => "famas",
            Self::Galil => "galil",
            Self::Aug => "aug",
            Self::Sg552 => "sg552",
            Self::Scout => "scout",
            Self::Mp5 => "mp5",
            Self::P90 => "p90",
            Self::Ump45 => "ump45",
            Self::Mac10 => "mac10",
            Self::Tmp => "tmp",
            Self::M3 => "m3",
            Self::Xm1014 => "xm1014",
            Self::M249 => "m249",
            Self::P228 => "p228",
            Self::FiveSeven => "fiveseven",
            Self::Elite => "elite",
            Self::G3sg1 => "g3sg1",
            Self::Sg550 => "sg550",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.key() == key)
    }

    /// Classifies a GoldSrc first-person viewmodel path (`models/v_*.mdl`) into a `WeaponSlot`.
    pub fn from_viewmodel(model_name: &str) -> Option<Self> {
        let stem = model_name
            .rsplit(['/', '\\'])
            .next()?
            .strip_prefix("v_")?
            .strip_suffix(".mdl")?;
        let slot = match stem {
            "ak47" => Self::Ak47,
            "m4a1" => Self::M4a1,
            "awp" => Self::Awp,
            "deagle" => Self::Deagle,
            "usp" => Self::Usp,
            "glock18" => Self::Glock,
            "famas" => Self::Famas,
            "galil" => Self::Galil,
            "aug" => Self::Aug,
            "sg552" => Self::Sg552,
            "scout" => Self::Scout,
            "mp5" => Self::Mp5,
            "p90" => Self::P90,
            "ump45" => Self::Ump45,
            "mac10" => Self::Mac10,
            "tmp" => Self::Tmp,
            "m3" => Self::M3,
            "xm1014" => Self::Xm1014,
            "m249" => Self::M249,
            "p228" => Self::P228,
            "fiveseven" => Self::FiveSeven,
            "elite" => Self::Elite,
            "g3sg1" => Self::G3sg1,
            "sg550" => Self::Sg550,
            _ => return None,
        };
        Some(slot)
    }

    #[inline]
    pub const fn is_sniper(self) -> bool {
        matches!(self, Self::Awp | Self::Scout | Self::G3sg1 | Self::Sg550)
    }

    /// Returns authentic CS 1.6 weapon ballistics (base damage, range modifier, wall penetration).
    pub const fn ballistics(self) -> WeaponBallistics {
        match self {
            Self::Ak47 => WeaponBallistics::new(36.0, 0.98, 2, 39.0, 5000.0, 8192.0),
            Self::M4a1 => WeaponBallistics::new(32.0, 0.97, 2, 35.0, 4000.0, 8192.0),
            Self::Awp => WeaponBallistics::new(115.0, 0.99, 3, 45.0, 8000.0, 8192.0),
            Self::Deagle => WeaponBallistics::new(54.0, 0.81, 2, 30.0, 1000.0, 4096.0),
            Self::Usp => WeaponBallistics::new(34.0, 0.79, 1, 15.0, 500.0, 4096.0),
            Self::Glock => WeaponBallistics::new(25.0, 0.75, 1, 21.0, 800.0, 4096.0),
            Self::Famas => WeaponBallistics::new(30.0, 0.96, 2, 35.0, 4000.0, 8192.0),
            Self::Galil => WeaponBallistics::new(30.0, 0.98, 2, 35.0, 4000.0, 8192.0),
            Self::Aug => WeaponBallistics::new(32.0, 0.96, 2, 35.0, 4000.0, 8192.0),
            Self::Sg552 => WeaponBallistics::new(33.0, 0.955, 2, 35.0, 4000.0, 8192.0),
            Self::Scout => WeaponBallistics::new(75.0, 0.98, 3, 39.0, 5000.0, 8192.0),
            Self::Mp5 => WeaponBallistics::new(26.0, 0.84, 1, 21.0, 800.0, 4096.0),
            Self::P90 => WeaponBallistics::new(21.0, 0.885, 1, 30.0, 2000.0, 4096.0),
            Self::Ump45 => WeaponBallistics::new(30.0, 0.82, 1, 15.0, 500.0, 4096.0),
            Self::Mac10 => WeaponBallistics::new(29.0, 0.82, 1, 15.0, 500.0, 4096.0),
            Self::Tmp => WeaponBallistics::new(20.0, 0.85, 1, 21.0, 800.0, 4096.0),
            Self::M3 | Self::Xm1014 => WeaponBallistics::new(22.0, 0.70, 0, 0.0, 0.0, 3048.0),
            Self::M249 => WeaponBallistics::new(32.0, 0.97, 2, 35.0, 4000.0, 8192.0),
            Self::P228 => WeaponBallistics::new(32.0, 0.80, 1, 25.0, 800.0, 4096.0),
            Self::FiveSeven => WeaponBallistics::new(20.0, 0.885, 1, 30.0, 2000.0, 4096.0),
            Self::Elite => WeaponBallistics::new(24.0, 0.75, 1, 21.0, 800.0, 4096.0),
            Self::G3sg1 => WeaponBallistics::new(80.0, 0.98, 3, 39.0, 5000.0, 8192.0),
            Self::Sg550 => WeaponBallistics::new(70.0, 0.98, 2, 35.0, 4000.0, 8192.0),
            Self::Global => WeaponBallistics::new(32.0, 0.95, 2, 35.0, 4000.0, 8192.0),
        }
    }
}

/// CS 1.6 firearm ballistic constants used by AutoWall damage prediction.
#[derive(Debug, Clone, Copy)]
pub struct WeaponBallistics {
    pub damage: f32,
    pub range_modifier: f32,
    pub penetration: i32,
    pub pen_power: f32,
    pub pen_distance: f32,
    pub max_range: f32,
}

impl WeaponBallistics {
    pub const fn new(
        damage: f32,
        range_modifier: f32,
        penetration: i32,
        pen_power: f32,
        pen_distance: f32,
        max_range: f32,
    ) -> Self {
        Self {
            damage,
            range_modifier,
            penetration,
            pen_power,
            pen_distance,
            max_range,
        }
    }
}

/// GoldSrc CS 1.6 hitgroup damage multiplier (`CBasePlayer::TraceAttack`).
#[inline]
pub const fn hitgroup_damage_multiplier(group: i32) -> f32 {
    match group {
        1 => 4.0,
        3 => 1.25,
        6 | 7 => 0.75,
        _ => 1.0,
    }
}
