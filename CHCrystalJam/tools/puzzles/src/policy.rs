//! Campaign level policy: content numbering, gem unlocks, field ceilings and
//! selection modes.
//!
//! Campaign levels are explicit one-based *content* numbers. They are
//! independent of collection ordering and physical save slots: those values
//! may be carried on [`PolicyInput`] but never influence validation or the
//! resulting [`CampaignPolicy`]. Standalone solving, lab fixtures and
//! historical recipes are not required to consult this module.

use std::fmt;

use crate::rules::MAX_ENERGY;

/// Highest one-based campaign content number.
pub const MAX_CAMPAIGN_LEVEL: u32 = 254;
/// Largest representable axis / numeric budget accepted by policy inputs.
pub const MAX_POLICY_NUMBER: u32 = 254;
/// Maximum board area in cells (30x30).
pub const MAX_CAMPAIGN_CELLS: u32 = 900;
/// Largest field axis in the final Master band.
pub const MAX_CAMPAIGN_WIDTH: u32 = 30;
/// Largest field axis in the final Master band.
pub const MAX_CAMPAIGN_HEIGHT: u32 = 30;

/// The seven late-game gem kinds, addressed by their tile symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gem {
    Sapphire,
    Ruby,
    Emerald,
    Amethyst,
    Topaz,
    RoseQuartz,
    Aquamarine,
}

impl Gem {
    /// Canonical order: original four, then Topaz, Rose Quartz, Aquamarine.
    pub const ALL: [Gem; 7] = [
        Gem::Sapphire,
        Gem::Ruby,
        Gem::Emerald,
        Gem::Amethyst,
        Gem::Topaz,
        Gem::RoseQuartz,
        Gem::Aquamarine,
    ];

    /// Original frozen campaign gems: `s`, `r`, `g`, `a`.
    pub const ORIGINAL: [Gem; 4] = [Gem::Sapphire, Gem::Ruby, Gem::Emerald, Gem::Amethyst];

    pub fn symbol(self) -> char {
        match self {
            Gem::Sapphire => 's',
            Gem::Ruby => 'r',
            Gem::Emerald => 'g',
            Gem::Amethyst => 'a',
            Gem::Topaz => 't',
            Gem::RoseQuartz => 'q',
            Gem::Aquamarine => 'w',
        }
    }

    pub fn from_symbol(symbol: char) -> Option<Gem> {
        match symbol {
            's' => Some(Gem::Sapphire),
            'r' => Some(Gem::Ruby),
            'g' => Some(Gem::Emerald),
            'a' => Some(Gem::Amethyst),
            't' => Some(Gem::Topaz),
            'q' => Some(Gem::RoseQuartz),
            'w' => Some(Gem::Aquamarine),
            _ => None,
        }
    }

    /// Bit position in canonical order (0..7).
    pub fn bit(self) -> u8 {
        match self {
            Gem::Sapphire => 0,
            Gem::Ruby => 1,
            Gem::Emerald => 2,
            Gem::Amethyst => 3,
            Gem::Topaz => 4,
            Gem::RoseQuartz => 5,
            Gem::Aquamarine => 6,
        }
    }
}

/// Deterministic bit set of gems in canonical order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GemSet(u8);

impl GemSet {
    pub const EMPTY: GemSet = GemSet(0);

    pub fn empty() -> GemSet {
        GemSet(0)
    }

    pub fn from_gems(gems: &[Gem]) -> GemSet {
        let mut set = GemSet::empty();
        for &gem in gems {
            set.insert(gem);
        }
        set
    }

    pub fn original() -> GemSet {
        GemSet::from_gems(&Gem::ORIGINAL)
    }

    pub fn all() -> GemSet {
        GemSet::from_gems(&Gem::ALL)
    }

    pub fn insert(&mut self, gem: Gem) {
        self.0 |= 1 << gem.bit();
    }

    pub fn contains(self, gem: Gem) -> bool {
        self.0 & (1 << gem.bit()) != 0
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn is_subset_of(self, other: GemSet) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Gem> {
        Gem::ALL.into_iter().filter(move |gem| self.contains(*gem))
    }

    /// Symbols in canonical order.
    pub fn symbols(self) -> Vec<char> {
        self.iter().map(Gem::symbol).collect()
    }
}

/// Campaign progression band derived solely from the content number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CampaignBand {
    /// Levels 1..=42: frozen campaign content.
    Frozen,
    /// Levels 43..=49: Expert, original gems, up to 18x16, spare 0..=1.
    Expert,
    /// Levels 50..=59: Super Expert, originals + Topaz, up to 24x20, spare 1.
    SuperExpertTopaz,
    /// Levels 60..=69: Super Expert, + Rose Quartz, up to 26x22, spare 1.
    SuperExpertRoseQuartz,
    /// Levels 70..=79: Super Expert, + Aquamarine (full seven), up to 28x24,
    /// spare 1.
    SuperExpertAquamarine,
    /// Levels 80..=254: Master, full seven gems, up to 30x30, spare 0..=1.
    Master,
}

impl CampaignBand {
    pub fn of_level(level: u32) -> Result<CampaignBand, PolicyError> {
        validate_level(level)
    }

    /// Human-readable difficulty name (distinct from collection and slot).
    pub fn difficulty_name(self) -> &'static str {
        match self {
            CampaignBand::Frozen => "Frozen",
            CampaignBand::Expert => "Expert",
            CampaignBand::SuperExpertTopaz
            | CampaignBand::SuperExpertRoseQuartz
            | CampaignBand::SuperExpertAquamarine => "Super Expert",
            CampaignBand::Master => "Master",
        }
    }

    /// Maximum field width (a ceiling, not a required dimension).
    pub fn max_width(self) -> u32 {
        match self {
            CampaignBand::Frozen | CampaignBand::Expert => 18,
            CampaignBand::SuperExpertTopaz => 24,
            CampaignBand::SuperExpertRoseQuartz => 26,
            CampaignBand::SuperExpertAquamarine => 28,
            CampaignBand::Master => 30,
        }
    }

    /// Maximum field height (a ceiling, not a required dimension).
    pub fn max_height(self) -> u32 {
        match self {
            CampaignBand::Frozen | CampaignBand::Expert => 16,
            CampaignBand::SuperExpertTopaz => 20,
            CampaignBand::SuperExpertRoseQuartz => 22,
            CampaignBand::SuperExpertAquamarine => 24,
            CampaignBand::Master => 30,
        }
    }

    /// Cumulative allowed gem pool.
    pub fn allowed_gems(self) -> GemSet {
        match self {
            CampaignBand::Frozen | CampaignBand::Expert => GemSet::original(),
            CampaignBand::SuperExpertTopaz => GemSet::from_gems(&[
                Gem::Sapphire,
                Gem::Ruby,
                Gem::Emerald,
                Gem::Amethyst,
                Gem::Topaz,
            ]),
            CampaignBand::SuperExpertRoseQuartz => GemSet::from_gems(&[
                Gem::Sapphire,
                Gem::Ruby,
                Gem::Emerald,
                Gem::Amethyst,
                Gem::Topaz,
                Gem::RoseQuartz,
            ]),
            CampaignBand::SuperExpertAquamarine | CampaignBand::Master => GemSet::all(),
        }
    }

    /// Inclusive `(min, max)` spare-energy budget for this band.
    pub fn spare_range(self) -> (u32, u32) {
        match self {
            CampaignBand::Frozen => (0, 2),
            CampaignBand::Expert | CampaignBand::Master => (0, 1),
            CampaignBand::SuperExpertTopaz
            | CampaignBand::SuperExpertRoseQuartz
            | CampaignBand::SuperExpertAquamarine => (1, 1),
        }
    }

    pub fn allows_spare(self, spare: u32) -> bool {
        let (min, max) = self.spare_range();
        (min..=max).contains(&spare)
    }

    /// Tight/exact play is legal only where spare 0 is permitted.
    pub fn allows_tight(self) -> bool {
        self.allows_spare(0)
    }

    pub fn allows_mode(self, mode: SelectionMode, spare: u32) -> bool {
        match mode {
            SelectionMode::Tight => spare == 0 && self.allows_tight(),
            SelectionMode::Standard | SelectionMode::Strict => {
                spare >= 1 && self.allows_spare(spare)
            }
        }
    }
}

/// Selection strategy mode. Distinct from campaign unlocks and field ceilings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectionMode {
    /// Forgiving standard play, budget `B = M + 1` where spare is 1.
    Standard,
    /// Stricter but still recoverable profile; requires spare >= 1.
    Strict,
    /// Deliberate exact/tight challenge requiring spare 0; illegal where the
    /// band mandates a spare energy.
    Tight,
}

impl SelectionMode {
    pub const ALL: [SelectionMode; 3] = [
        SelectionMode::Standard,
        SelectionMode::Strict,
        SelectionMode::Tight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SelectionMode::Standard => "standard",
            SelectionMode::Strict => "strict",
            SelectionMode::Tight => "tight",
        }
    }
}

impl fmt::Display for SelectionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Tunable difficulty metric based on paid-cut ranges. These ranges are
/// *not* hard unlocks or size limits and never participate in validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StrategyBand {
    Beginner,
    Medium,
    Expert,
    SuperExpert,
    Master,
}

impl StrategyBand {
    pub const ALL: [StrategyBand; 5] = [
        StrategyBand::Beginner,
        StrategyBand::Medium,
        StrategyBand::Expert,
        StrategyBand::SuperExpert,
        StrategyBand::Master,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StrategyBand::Beginner => "Beginner",
            StrategyBand::Medium => "Medium",
            StrategyBand::Expert => "Expert",
            StrategyBand::SuperExpert => "Super Expert",
            StrategyBand::Master => "Master",
        }
    }

    pub fn min_paid_cuts(self) -> u32 {
        match self {
            StrategyBand::Beginner => 10,
            StrategyBand::Medium => 5,
            StrategyBand::Expert => 3,
            StrategyBand::SuperExpert => 2,
            StrategyBand::Master => 1,
        }
    }

    /// `None` means no upper bound (Beginner is 10+).
    pub fn max_paid_cuts(self) -> Option<u32> {
        match self {
            StrategyBand::Beginner => None,
            StrategyBand::Medium => Some(20),
            StrategyBand::Expert => Some(10),
            StrategyBand::SuperExpert => Some(6),
            StrategyBand::Master => Some(4),
        }
    }

    pub fn allows_paid_cuts(self, paid_cuts: u32) -> bool {
        paid_cuts >= self.min_paid_cuts()
            && self.max_paid_cuts().map_or(true, |max| paid_cuts <= max)
    }
}

impl fmt::Display for StrategyBand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Identifies which explicit input was missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PolicyField {
    Level,
    Width,
    Height,
    Spare,
    Mode,
}

impl PolicyField {
    pub fn name(self) -> &'static str {
        match self {
            PolicyField::Level => "level",
            PolicyField::Width => "width",
            PolicyField::Height => "height",
            PolicyField::Spare => "spare",
            PolicyField::Mode => "mode",
        }
    }
}

/// Deterministic policy validation error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PolicyError {
    MissingField(PolicyField),
    ZeroLevel,
    LevelOverflow(u32),
    ZeroWidth,
    ZeroHeight,
    WidthOverflow(u32),
    HeightOverflow(u32),
    OversizedWidth {
        width: u32,
        max: u32,
    },
    OversizedHeight {
        height: u32,
        max: u32,
    },
    AreaExceeded {
        width: u32,
        height: u32,
        max_cells: u32,
    },
    EmptyGemSubset,
    InvalidGem(char),
    DuplicateGem(char),
    GemNotUnlocked {
        gem: char,
        level: u32,
    },
    SpareOverflow(u32),
    SpareNotAllowed {
        spare: u32,
        min: u32,
        max: u32,
    },
    ModeSpareMismatch {
        mode: SelectionMode,
        spare: u32,
    },
    TightNotAllowed {
        level: u32,
    },
    BudgetOverflow {
        minimum: u32,
        spare: u32,
        max: u32,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            PolicyError::MissingField(field) => write!(f, "missing {}", field.name()),
            PolicyError::ZeroLevel => f.write_str("level must be at least 1"),
            PolicyError::LevelOverflow(level) => {
                write!(f, "level {level} exceeds maximum {MAX_CAMPAIGN_LEVEL}")
            }
            PolicyError::ZeroWidth => f.write_str("width must be at least 1"),
            PolicyError::ZeroHeight => f.write_str("height must be at least 1"),
            PolicyError::WidthOverflow(width) => {
                write!(
                    f,
                    "width {width} exceeds maximum representable {MAX_POLICY_NUMBER}"
                )
            }
            PolicyError::HeightOverflow(height) => {
                write!(
                    f,
                    "height {height} exceeds maximum representable {MAX_POLICY_NUMBER}"
                )
            }
            PolicyError::OversizedWidth { width, max } => {
                write!(f, "width {width} exceeds band maximum {max}")
            }
            PolicyError::OversizedHeight { height, max } => {
                write!(f, "height {height} exceeds band maximum {max}")
            }
            PolicyError::AreaExceeded {
                width,
                height,
                max_cells,
            } => write!(
                f,
                "board area {width}x{height} exceeds the {max_cells}-cell limit"
            ),
            PolicyError::EmptyGemSubset => f.write_str("gem subset must not be empty"),
            PolicyError::InvalidGem(gem) => write!(f, "invalid gem symbol '{gem}'"),
            PolicyError::DuplicateGem(gem) => write!(f, "duplicate gem symbol '{gem}'"),
            PolicyError::GemNotUnlocked { gem, level } => {
                write!(f, "gem '{gem}' is not unlocked at level {level}")
            }
            PolicyError::SpareOverflow(spare) => {
                write!(f, "spare energy {spare} exceeds maximum {MAX_ENERGY}")
            }
            PolicyError::SpareNotAllowed { spare, min, max } => {
                write!(
                    f,
                    "spare energy {spare} is outside allowed range {min}..={max}"
                )
            }
            PolicyError::ModeSpareMismatch { mode, spare } => {
                write!(
                    f,
                    "selection mode {mode} is incompatible with spare energy {spare}"
                )
            }
            PolicyError::TightNotAllowed { level } => {
                write!(f, "tight selection mode is not allowed at level {level}")
            }
            PolicyError::BudgetOverflow {
                minimum,
                spare,
                max,
            } => {
                let total = minimum as u64 + spare as u64;
                write!(
                    f,
                    "energy budget {minimum}+{spare}={total} exceeds maximum {max}"
                )
            }
        }
    }
}

impl std::error::Error for PolicyError {}

/// Explicit, optional campaign policy inputs. Missing values remain distinct
/// from zero so callers cannot silently default a field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyInput {
    /// One-based content number.
    pub level: Option<u32>,
    /// Collection name; carried for identity only, never validated or compared.
    pub collection: Option<String>,
    /// Physical save slot; carried for identity only, never validated or compared.
    pub physical_slot: Option<u32>,
    /// Board width ceiling check input (actual width).
    pub width: Option<u32>,
    /// Board height ceiling check input (actual height).
    pub height: Option<u32>,
    /// Optional requested gem-letters subset. `None` means the full band pool.
    pub gems: Option<Vec<char>>,
    /// Spare energy budget.
    pub spare: Option<u32>,
    /// Selection mode.
    pub mode: Option<SelectionMode>,
}

impl PolicyInput {
    /// Construct an input missing optional gem subset; collection and slot are
    /// left unset.
    pub fn new(
        level: u32,
        width: u32,
        height: u32,
        spare: u32,
        mode: SelectionMode,
    ) -> PolicyInput {
        PolicyInput {
            level: Some(level),
            collection: None,
            physical_slot: None,
            width: Some(width),
            height: Some(height),
            gems: None,
            spare: Some(spare),
            mode: Some(mode),
        }
    }

    pub fn with_gems(mut self, gems: &[char]) -> PolicyInput {
        self.gems = Some(gems.to_vec());
        self
    }

    pub fn with_collection(mut self, collection: impl Into<String>) -> PolicyInput {
        self.collection = Some(collection.into());
        self
    }

    pub fn with_slot(mut self, slot: u32) -> PolicyInput {
        self.physical_slot = Some(slot);
        self
    }

    /// Validate and resolve this input into a campaign policy.
    pub fn evaluate(&self) -> Result<CampaignPolicy, PolicyError> {
        evaluate_policy(self)
    }
}

/// Resolved campaign policy. Collection and physical slot are intentionally
/// absent so reordered collections or slots yield identical policies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignPolicy {
    pub level: u32,
    pub band: CampaignBand,
    pub width: u32,
    pub height: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub spare: u32,
    pub min_spare: u32,
    pub max_spare: u32,
    pub mode: SelectionMode,
    pub allowed_gems: GemSet,
    pub requested_gems: GemSet,
}

impl CampaignPolicy {
    pub fn difficulty_name(&self) -> &'static str {
        self.band.difficulty_name()
    }

    pub fn spare_range(&self) -> (u32, u32) {
        (self.min_spare, self.max_spare)
    }

    /// Compute `B = M + spare`, rejecting overflow beyond [`MAX_ENERGY`].
    pub fn budget_for_minimum(&self, minimum: u32) -> Result<u16, PolicyError> {
        budget_for_minimum(minimum, self.spare)
    }

    /// True when the requested pool is the full band pool.
    pub fn uses_full_pool(&self) -> bool {
        self.requested_gems == self.allowed_gems
    }
}

/// Validate a content number and resolve its band.
pub fn validate_level(level: u32) -> Result<CampaignBand, PolicyError> {
    if level == 0 {
        return Err(PolicyError::ZeroLevel);
    }
    if level > MAX_CAMPAIGN_LEVEL {
        return Err(PolicyError::LevelOverflow(level));
    }
    Ok(match level {
        1..=42 => CampaignBand::Frozen,
        43..=49 => CampaignBand::Expert,
        50..=59 => CampaignBand::SuperExpertTopaz,
        60..=69 => CampaignBand::SuperExpertRoseQuartz,
        70..=79 => CampaignBand::SuperExpertAquamarine,
        _ => CampaignBand::Master,
    })
}

/// Max `(width, height)` ceilings for a content number.
pub fn max_dimensions_for_level(level: u32) -> Result<(u32, u32), PolicyError> {
    let band = validate_level(level)?;
    Ok((band.max_width(), band.max_height()))
}

/// Cumulative allowed gem pool for a content number.
pub fn allowed_gems_for_level(level: u32) -> Result<GemSet, PolicyError> {
    Ok(validate_level(level)?.allowed_gems())
}

/// Inclusive `(min, max)` spare range for a content number.
pub fn spare_range_for_level(level: u32) -> Result<(u32, u32), PolicyError> {
    Ok(validate_level(level)?.spare_range())
}

/// Compute `B = M + spare` with checked overflow against [`MAX_ENERGY`].
pub fn budget_for_minimum(minimum: u32, spare: u32) -> Result<u16, PolicyError> {
    let total = minimum as u64 + spare as u64;
    if minimum > MAX_ENERGY as u32 || spare > MAX_ENERGY as u32 || total > MAX_ENERGY as u64 {
        return Err(PolicyError::BudgetOverflow {
            minimum,
            spare,
            max: MAX_ENERGY as u32,
        });
    }
    Ok(total as u16)
}

/// Evaluate explicit policy inputs into a resolved [`CampaignPolicy`].
///
/// Validation order is fixed: level, width, height, area, spare/mode, gems.
/// Collection and physical slot are ignored.
pub fn evaluate_policy(input: &PolicyInput) -> Result<CampaignPolicy, PolicyError> {
    let level = input
        .level
        .ok_or(PolicyError::MissingField(PolicyField::Level))?;
    let band = validate_level(level)?;

    let width = input
        .width
        .ok_or(PolicyError::MissingField(PolicyField::Width))?;
    if width == 0 {
        return Err(PolicyError::ZeroWidth);
    }
    if width > MAX_POLICY_NUMBER {
        return Err(PolicyError::WidthOverflow(width));
    }

    let height = input
        .height
        .ok_or(PolicyError::MissingField(PolicyField::Height))?;
    if height == 0 {
        return Err(PolicyError::ZeroHeight);
    }
    if height > MAX_POLICY_NUMBER {
        return Err(PolicyError::HeightOverflow(height));
    }

    let cells = width as u64 * height as u64;
    if cells > MAX_CAMPAIGN_CELLS as u64 {
        return Err(PolicyError::AreaExceeded {
            width,
            height,
            max_cells: MAX_CAMPAIGN_CELLS,
        });
    }

    if width > band.max_width() {
        return Err(PolicyError::OversizedWidth {
            width,
            max: band.max_width(),
        });
    }
    if height > band.max_height() {
        return Err(PolicyError::OversizedHeight {
            height,
            max: band.max_height(),
        });
    }

    let spare = input
        .spare
        .ok_or(PolicyError::MissingField(PolicyField::Spare))?;
    if spare > MAX_POLICY_NUMBER {
        return Err(PolicyError::SpareOverflow(spare));
    }
    let mode = input
        .mode
        .ok_or(PolicyError::MissingField(PolicyField::Mode))?;
    let (min_spare, max_spare) = band.spare_range();
    match mode {
        SelectionMode::Tight => {
            if spare != 0 {
                return Err(PolicyError::ModeSpareMismatch { mode, spare });
            }
            if !band.allows_tight() {
                return Err(PolicyError::TightNotAllowed { level });
            }
        }
        SelectionMode::Standard | SelectionMode::Strict => {
            if !band.allows_spare(spare) {
                return Err(PolicyError::SpareNotAllowed {
                    spare,
                    min: min_spare,
                    max: max_spare,
                });
            }
            if spare == 0 {
                return Err(PolicyError::ModeSpareMismatch { mode, spare });
            }
        }
    }

    let allowed_gems = band.allowed_gems();
    let requested_gems = match &input.gems {
        None => allowed_gems,
        Some(letters) => {
            if letters.is_empty() {
                return Err(PolicyError::EmptyGemSubset);
            }
            let mut seen = GemSet::empty();
            for &symbol in letters {
                let gem = Gem::from_symbol(symbol).ok_or(PolicyError::InvalidGem(symbol))?;
                if seen.contains(gem) {
                    return Err(PolicyError::DuplicateGem(symbol));
                }
                if !allowed_gems.contains(gem) {
                    return Err(PolicyError::GemNotUnlocked { gem: symbol, level });
                }
                seen.insert(gem);
            }
            seen
        }
    };

    Ok(CampaignPolicy {
        level,
        band,
        width,
        height,
        max_width: band.max_width(),
        max_height: band.max_height(),
        spare,
        min_spare,
        max_spare,
        mode,
        allowed_gems,
        requested_gems,
    })
}
