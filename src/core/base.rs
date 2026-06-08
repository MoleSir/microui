use crate::error::Error;
use derive_new::new;

// ============================================================================
// Constants
// ============================================================================

pub const VERSION: &str = "2.02";
pub const COMMANDLIST_SIZE: usize = 256 * 1024;
pub const ROOTLIST_SIZE: usize = 32;
pub const CONTAINERSTACK_SIZE: usize = 32;
pub const CLIPSTACK_SIZE: usize = 32;
pub const IDSTACK_SIZE: usize = 32;
pub const LAYOUTSTACK_SIZE: usize = 16;
pub const CONTAINERPOOL_SIZE: usize = 48;
pub const TREENODEPOOL_SIZE: usize = 48;
pub const MAX_WIDTHS: usize = 16;
pub const MAX_FMT: usize = 127;

pub type Id = u32;
pub type Real = f32;

/// FNV-1a hash initial value
pub const HASH_INITIAL: Id = 0x811c9dc5;

/// An unclipped rect that covers a huge area, used to reset clipping.
pub const UNCLIPPED_RECT: Rect = Rect {
    x: 0,
    y: 0,
    w: 0x1000000,
    h: 0x1000000,
};

// ============================================================================
// Basic types
// ============================================================================

/// Opaque font handle. The meaning is defined by the user's FontMetrics
/// implementation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, new)]
pub struct Font(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, new)]
pub struct Vec2 {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, new)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, new)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

// ============================================================================
// Rect helpers
// ============================================================================

impl Rect {
    /// Expand the rect outward by `n` pixels on all sides.
    pub fn expand(self, n: i32) -> Self {
        Self {
            x: self.x - n,
            y: self.y - n,
            w: self.w + n * 2,
            h: self.h + n * 2,
        }
    }

    /// Return the intersection of two rects.
    pub fn intersect(self, other: Self) -> Self {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let mut x2 = (self.x + self.w).min(other.x + other.w);
        let mut y2 = (self.y + self.h).min(other.y + other.h);
        if x2 < x1 {
            x2 = x1;
        }
        if y2 < y1 {
            y2 = y1;
        }
        Self {
            x: x1,
            y: y1,
            w: x2 - x1,
            h: y2 - y1,
        }
    }

    /// Check whether the point `p` is inside this rect.
    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }
}

// ============================================================================
// Enums matching the C library
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipResult {
    /// The rect is fully contained within the clip region — no clipping needed.
    None = 0,
    /// The rect partially overlaps the clip region — must clip.
    Part = 1,
    /// The rect is fully outside the clip region — discard entirely.
    All = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum ColorId {
    Text = 0,
    Border,
    WindowBg,
    TitleBg,
    TitleText,
    PanelBg,
    Button,
    ButtonHover,
    ButtonFocus,
    Base,
    BaseHover,
    BaseFocus,
    ScrollBase,
    ScrollThumb,
    /// Sentinel — also serves as the colors array length.
    Max,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Close = 1,
    Check,
    Collapsed,
    Expanded,
    Max,
}

// ============================================================================
// Bitflags
// ============================================================================

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Res: u32 {
        const ACTIVE = 1 << 0;
        const SUBMIT = 1 << 1;
        const CHANGE = 1 << 2;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Opt: u32 {
        const ALIGNCENTER = 1 << 0;
        const ALIGNRIGHT  = 1 << 1;
        const NOINTERACT  = 1 << 2;
        const NOFRAME     = 1 << 3;
        const NORESIZE    = 1 << 4;
        const NOSCROLL    = 1 << 5;
        const NOCLOSE     = 1 << 6;
        const NOTITLE     = 1 << 7;
        const HOLDFOCUS   = 1 << 8;
        const AUTOSIZE    = 1 << 9;
        const POPUP       = 1 << 10;
        const CLOSED      = 1 << 11;
        const EXPANDED    = 1 << 12;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct MouseBtn: u32 {
        const LEFT   = 1 << 0;
        const RIGHT  = 1 << 1;
        const MIDDLE = 1 << 2;
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Key: u32 {
        const SHIFT     = 1 << 0;
        const CTRL      = 1 << 1;
        const ALT       = 1 << 2;
        const BACKSPACE = 1 << 3;
        const RETURN    = 1 << 4;
    }
}

// ============================================================================
// Command
// ============================================================================

#[derive(Clone, Debug)]
pub enum Command {
    /// Jump to `dst` index in the command list (used for container chaining).
    Jump { dst: usize },
    /// Set the current clipping rectangle.
    Clip { rect: Rect },
    /// Draw a filled rectangle.
    Rect { rect: Rect, color: Color },
    /// Draw a text string.
    Text {
        font: Font,
        pos: Vec2,
        color: Color,
        text: String,
    },
    /// Draw an icon.
    Icon {
        rect: Rect,
        id: Icon,
        color: Color,
    },
}

// ============================================================================
// Pool
// ============================================================================

#[derive(Clone, Copy, Debug, Default)]
pub struct PoolItem {
    pub id: Id,
    pub last_update: i32,
}

/// Fixed-size pool for containers.
pub struct ContainerPool {
    pub items: [PoolItem; CONTAINERPOOL_SIZE],
    pub containers: [Container; CONTAINERPOOL_SIZE],
}

impl Default for ContainerPool {
    fn default() -> Self {
        Self {
            items: [PoolItem::default(); CONTAINERPOOL_SIZE],
            containers: std::array::from_fn(|_| Container::default()),
        }
    }
}

impl ContainerPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Find the slot with the oldest `last_update` and assign it to `id`.
    /// Returns an error if all slots are from the current frame (pool exhausted).
    pub fn init(&mut self, frame: i32, id: Id) -> Result<usize, Error> {
        let mut n = 0usize;
        let mut f = frame;
        for (i, item) in self.items.iter().enumerate() {
            if item.last_update < f {
                f = item.last_update;
                n = i;
            }
        }
        if self.items[n].last_update >= frame {
            return Err(Error::ContainerPoolExhausted);
        }
        self.items[n].id = id;
        self.items[n].last_update = frame;
        Ok(n)
    }

    /// Find a pool slot by id. Returns `Some(index)` if found.
    pub fn get(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    /// Mark a pool slot as used in the current frame.
    pub fn update(&mut self, frame: i32, idx: usize) {
        self.items[idx].last_update = frame;
    }

    /// Clear a pool slot (reset its id).
    pub fn clear(&mut self, idx: usize) {
        self.items[idx] = PoolItem::default();
    }
}

/// Fixed-size pool for tree nodes (no associated data, just id tracking).
pub struct TreeNodePool {
    pub items: [PoolItem; TREENODEPOOL_SIZE],
}

impl Default for TreeNodePool {
    fn default() -> Self {
        Self {
            items: [PoolItem::default(); TREENODEPOOL_SIZE],
        }
    }
}

impl TreeNodePool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Find the slot with the oldest `last_update` and assign it to `id`.
    /// Returns an error if all slots are from the current frame (pool exhausted).
    pub fn init(&mut self, frame: i32, id: Id) -> Result<usize, Error> {
        let mut n = 0usize;
        let mut f = frame;
        for (i, item) in self.items.iter().enumerate() {
            if item.last_update < f {
                f = item.last_update;
                n = i;
            }
        }
        if self.items[n].last_update >= frame {
            return Err(Error::TreeNodePoolExhausted);
        }
        self.items[n].id = id;
        self.items[n].last_update = frame;
        Ok(n)
    }

    /// Find a pool slot by id.
    pub fn get(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    /// Mark a pool slot as used in the current frame.
    pub fn update(&mut self, frame: i32, idx: usize) {
        self.items[idx].last_update = frame;
    }

    /// Clear a pool slot.
    pub fn clear(&mut self, idx: usize) {
        self.items[idx] = PoolItem::default();
    }
}

// ============================================================================
// Layout
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub body: Rect,
    pub next: Rect,
    pub position: Vec2,
    pub size: Vec2,
    pub max: Vec2,
    pub widths: [i32; MAX_WIDTHS],
    pub items: i32,
    pub item_index: i32,
    pub next_row: i32,
    pub next_type: i32,
    pub indent: i32,
}

// ============================================================================
// Container
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct Container {
    /// Index of the head Jump command in `command_list`, if set.
    pub head_idx: Option<usize>,
    /// Index of the tail Jump command in `command_list`, if set.
    pub tail_idx: Option<usize>,
    pub rect: Rect,
    pub body: Rect,
    pub content_size: Vec2,
    pub scroll: Vec2,
    pub zindex: i32,
    pub open: bool,
}

// ============================================================================
// Style
// ============================================================================

#[derive(Clone, Debug)]
pub struct Style {
    pub font: Font,
    pub size: Vec2,
    pub padding: i32,
    pub spacing: i32,
    pub indent: i32,
    pub title_height: i32,
    pub scrollbar_size: i32,
    pub thumb_size: i32,
    pub colors: [Color; ColorId::Max as usize],
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: Font::default(),
            size: Vec2::new(68, 10),
            padding: 5,
            spacing: 4,
            indent: 24,
            title_height: 24,
            scrollbar_size: 12,
            thumb_size: 8,
            colors: [
                Color::new(230, 230, 230, 255), // Text
                Color::new(25, 25, 25, 255),    // Border
                Color::new(50, 50, 50, 255),    // WindowBg
                Color::new(25, 25, 25, 255),    // TitleBg
                Color::new(240, 240, 240, 255), // TitleText
                Color::new(0, 0, 0, 0),         // PanelBg
                Color::new(75, 75, 75, 255),    // Button
                Color::new(95, 95, 95, 255),    // ButtonHover
                Color::new(115, 115, 115, 255),  // ButtonFocus
                Color::new(30, 30, 30, 255),    // Base
                Color::new(35, 35, 35, 255),    // BaseHover
                Color::new(40, 40, 40, 255),    // BaseFocus
                Color::new(43, 43, 43, 255),    // ScrollBase
                Color::new(30, 30, 30, 255),    // ScrollThumb
            ],
        }
    }
}
