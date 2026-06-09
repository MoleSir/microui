use super::base::*;
use crate::error::{Error, Result};

// ============================================================================
// FontMetrics trait — user-provided text measurement
// ============================================================================

pub trait FontMetrics {
    /// Return the width of `text` when rendered with `font`, in pixels.
    fn text_width(&self, font: Font, text: &str) -> i32;

    /// Return the line height for `font`, in pixels.
    fn text_height(&self, font: Font) -> i32;
}

// ============================================================================
// Context
// ============================================================================

pub struct Context {
    /// User-provided text measurement callbacks.
    pub fonts: Box<dyn FontMetrics>,

    // —— retained style ——
    pub style: Style,

    // —— interaction state ——
    pub hover: Id,
    pub focus: Id,
    pub last_id: Id,
    pub last_rect: Rect,
    pub last_zindex: i32,
    pub updated_focus: bool,
    pub frame: i32,

    // —— depth counters for matching begin/end pairs ——
    pub window_depth: u32,
    pub treenode_depth: u32,
    pub panel_depth: u32,

    pub hover_root: Option<usize>,
    pub next_hover_root: Option<usize>,
    pub scroll_target: Option<usize>,

    pub number_edit_buf: String,
    pub number_edit: Id,

    // —— command list ——
    pub command_list: Vec<Command>,

    // —— root list (sorted by zindex in end()) ——
    pub root_list: Vec<usize>,

    // —— stacks (indices into the container pool, or plain values) ——
    pub container_stack: Vec<usize>,
    pub clip_stack: Vec<Rect>,
    pub id_stack: Vec<Id>,
    pub layout_stack: Vec<Layout>,

    // —— pools ——
    pub container_pool: ContainerPool,
    pub treenode_pool: TreeNodePool,

    // —— input state ——
    pub mouse_pos: Vec2,
    pub last_mouse_pos: Vec2,
    pub mouse_delta: Vec2,
    pub scroll_delta: Vec2,
    pub mouse_down: MouseBtn,
    pub mouse_pressed: MouseBtn,
    pub key_down: Key,
    pub key_pressed: Key,
    pub input_text: String,
}

impl Context {
    // ========================================================================
    // Construction
    // ========================================================================

    pub fn new(fonts: Box<dyn FontMetrics>) -> Self {
        Self {
            fonts,
            style: Style::default(),
            hover: 0,
            focus: 0,
            last_id: 0,
            last_rect: Rect::default(),
            last_zindex: 0,
            updated_focus: false,
            frame: 0,
            window_depth: 0,
            treenode_depth: 0,
            panel_depth: 0,
            hover_root: None,
            next_hover_root: None,
            scroll_target: None,
            number_edit_buf: String::new(),
            number_edit: 0,
            command_list: Vec::with_capacity(4096),
            root_list: Vec::with_capacity(ROOTLIST_SIZE),
            container_stack: Vec::with_capacity(CONTAINERSTACK_SIZE),
            clip_stack: Vec::with_capacity(CLIPSTACK_SIZE),
            id_stack: Vec::with_capacity(IDSTACK_SIZE),
            layout_stack: Vec::with_capacity(LAYOUTSTACK_SIZE),
            container_pool: ContainerPool::new(),
            treenode_pool: TreeNodePool::new(),
            mouse_pos: Vec2::default(),
            last_mouse_pos: Vec2::default(),
            mouse_delta: Vec2::default(),
            scroll_delta: Vec2::default(),
            mouse_down: MouseBtn::empty(),
            mouse_pressed: MouseBtn::empty(),
            key_down: Key::empty(),
            key_pressed: Key::empty(),
            input_text: String::new(),
        }
    }

    // ========================================================================
    // Frame lifecycle
    // ========================================================================

    /// Begin a new frame. Must be called before any widget functions.
    pub fn begin(&mut self) {
        self.command_list.clear();
        self.root_list.clear();
        self.scroll_target = None;
        self.hover_root = self.next_hover_root;
        self.next_hover_root = None;
        self.mouse_delta.x = self.mouse_pos.x - self.last_mouse_pos.x;
        self.mouse_delta.y = self.mouse_pos.y - self.last_mouse_pos.y;
        self.frame += 1;
    }

    /// End the current frame. Processes scroll input, sorts root containers by
    /// zindex, and wires up the command-list jump chain for rendering.
    pub fn end(&mut self) -> Result<()> {
        // Verify stacks are balanced
        if !self.container_stack.is_empty() {
            return Err(Error::StackNotEmpty {
                name: "container_stack",
                remaining: self.container_stack.len(),
            });
        }
        if !self.clip_stack.is_empty() {
            return Err(Error::StackNotEmpty {
                name: "clip_stack",
                remaining: self.clip_stack.len(),
            });
        }
        if !self.id_stack.is_empty() {
            return Err(Error::StackNotEmpty {
                name: "id_stack",
                remaining: self.id_stack.len(),
            });
        }
        if !self.layout_stack.is_empty() {
            return Err(Error::StackNotEmpty {
                name: "layout_stack",
                remaining: self.layout_stack.len(),
            });
        }

        // Handle scroll input on the scroll target
        if let Some(target_idx) = self.scroll_target {
            let cnt = &mut self.container_pool.containers[target_idx];
            cnt.scroll.x += self.scroll_delta.x;
            cnt.scroll.y += self.scroll_delta.y;
        }

        // Unset focus if focus id was not touched this frame
        if !self.updated_focus {
            self.focus = 0;
        }
        self.updated_focus = false;

        // Bring hover root to front if mouse was pressed on it
        if !self.mouse_pressed.is_empty() {
            if let Some(next_hr) = self.next_hover_root {
                let next_z = self.container_pool.containers[next_hr].zindex;
                if next_z < self.last_zindex && next_z >= 0 {
                    self.bring_to_front(next_hr);
                }
            }
        }

        // Reset input state
        self.key_pressed = Key::empty();
        self.input_text.clear();
        self.mouse_pressed = MouseBtn::empty();
        self.scroll_delta = Vec2::default();
        self.last_mouse_pos = self.mouse_pos;

        // Sort root containers by zindex (ascending → back-to-front)
        self.root_list.sort_by(|&a_idx, &b_idx| {
            self.container_pool.containers[a_idx]
                .zindex
                .cmp(&self.container_pool.containers[b_idx].zindex)
        });

        // Wire up command-list jump chain across root containers.
        let n = self.root_list.len();
        for i in 0..n {
            let cnt_idx = self.root_list[i];
            let cnt_head = self.container_pool.containers[cnt_idx]
                .head_idx
                .ok_or(Error::MissingHeadIndex)?;

            if i == 0 {
                // The very first command jumps to the first container's content
                if !self.command_list.is_empty() {
                    self.command_list[0] = Command::Jump { dst: cnt_head + 1 };
                }
            } else {
                // Previous container's tail jumps to this container's content.
                let prev_idx = self.root_list[i - 1];
                let prev_tail = self.container_pool.containers[prev_idx]
                    .tail_idx
                    .ok_or(Error::MissingTailIndex)?;
                self.command_list[prev_tail] = Command::Jump { dst: cnt_head + 1 };
            }

            if i == n - 1 {
                // Last container's tail jumps to end of command list.
                let cnt_tail = self.container_pool.containers[cnt_idx]
                    .tail_idx
                    .ok_or(Error::MissingTailIndex)?;
                self.command_list[cnt_tail] =
                    Command::Jump { dst: self.command_list.len() };
            }
        }

        Ok(())
    }

    // ========================================================================
    // Focus
    // ========================================================================

    pub fn set_focus(&mut self, id: Id) {
        self.focus = id;
        self.updated_focus = true;
    }

    // ========================================================================
    // ID management (FNV-1a hash chain)
    // ========================================================================

    /// Compute an id by hashing `data` on top of the current id-stack top
    /// (or `HASH_INITIAL` if the stack is empty). The result is stored in
    /// `self.last_id`.
    pub fn get_id(&mut self, data: &[u8]) -> Id {
        let mut hash = self.id_stack.last().copied().unwrap_or(HASH_INITIAL);
        for &byte in data {
            hash = (hash ^ byte as Id).wrapping_mul(0x01000193);
        }
        self.last_id = hash;
        hash
    }

    pub fn push_id(&mut self, data: &[u8]) -> Result<()> {
        let id = self.get_id(data);
        if self.id_stack.len() >= IDSTACK_SIZE {
            return Err(Error::StackOverflow("id_stack"));
        }
        self.id_stack.push(id);
        Ok(())
    }

    pub fn pop_id(&mut self) -> Result<()> {
        self.id_stack
            .pop()
            .ok_or(Error::StackUnderflow("id_stack"))
            .map(|_| ())
    }

    // ========================================================================
    // Clip rect stack
    // ========================================================================

    pub fn push_clip_rect(&mut self, rect: Rect) -> Result<()> {
        if self.clip_stack.len() >= CLIPSTACK_SIZE {
            return Err(Error::StackOverflow("clip_stack"));
        }
        let last = self.get_clip_rect()?;
        self.clip_stack.push(rect.intersect(last));
        Ok(())
    }

    pub fn pop_clip_rect(&mut self) -> Result<()> {
        self.clip_stack
            .pop()
            .ok_or(Error::StackUnderflow("clip_stack"))
            .map(|_| ())
    }

    pub fn get_clip_rect(&self) -> Result<Rect> {
        self.clip_stack
            .last()
            .copied()
            .ok_or(Error::StackUnderflow("clip_stack"))
    }

    /// Check how `r` relates to the current clip rect.
    pub fn check_clip(&self, r: Rect) -> Result<ClipResult> {
        let cr = self.get_clip_rect()?;
        if r.x > cr.x + cr.w
            || r.x + r.w < cr.x
            || r.y > cr.y + cr.h
            || r.y + r.h < cr.y
        {
            return Ok(ClipResult::All);
        }
        if r.x >= cr.x
            && r.x + r.w <= cr.x + cr.w
            && r.y >= cr.y
            && r.y + r.h <= cr.y + cr.h
        {
            return Ok(ClipResult::None);
        }
        Ok(ClipResult::Part)
    }

    // ========================================================================
    // Container access
    // ========================================================================

    /// Return the index of the container currently being built.
    pub fn get_current_container(&self) -> Result<usize> {
        self.container_stack
            .last()
            .copied()
            .ok_or(Error::StackUnderflow("container_stack"))
    }

    /// Get or create a container by name.
    pub fn get_container(&mut self, name: &str) -> Result<&mut Container> {
        let id = self.get_id(name.as_bytes());
        let idx = self.get_container_by_id(id, Opt::empty())?;
        let idx = idx.ok_or(Error::ContainerNotFound(id))?;
        Ok(&mut self.container_pool.containers[idx])
    }

    /// Bring a container to the front (assign it the highest zindex).
    pub fn bring_to_front(&mut self, cnt_idx: usize) {
        self.last_zindex += 1;
        self.container_pool.containers[cnt_idx].zindex = self.last_zindex;
    }

    // ========================================================================
    // Input handlers
    // ========================================================================

    pub fn input_mousemove(&mut self, x: i32, y: i32) {
        self.mouse_pos = Vec2::new(x, y);
    }

    pub fn input_mousedown(&mut self, x: i32, y: i32, btn: MouseBtn) {
        self.input_mousemove(x, y);
        self.mouse_down |= btn;
        self.mouse_pressed |= btn;
    }

    pub fn input_mouseup(&mut self, x: i32, y: i32, btn: MouseBtn) {
        self.input_mousemove(x, y);
        self.mouse_down &= !btn;
    }

    pub fn input_scroll(&mut self, x: i32, y: i32) {
        self.scroll_delta.x += x;
        self.scroll_delta.y += y;
    }

    pub fn input_keydown(&mut self, key: Key) {
        self.key_pressed |= key;
        self.key_down |= key;
    }

    pub fn input_keyup(&mut self, key: Key) {
        self.key_down &= !key;
    }

    pub fn input_text(&mut self, text: &str) {
        self.input_text.push_str(text);
    }

    // ========================================================================
    // Command list — building
    // ========================================================================

    fn push_jump(&mut self, dst: usize) -> usize {
        let idx = self.command_list.len();
        self.command_list.push(Command::Jump { dst });
        idx
    }

    pub fn set_clip(&mut self, rect: Rect) {
        self.command_list.push(Command::Clip { rect });
    }

    pub fn draw_rect(&mut self, rect: Rect, color: Color) -> Result<()> {
        let rect = rect.intersect(self.get_clip_rect()?);
        if rect.w > 0 && rect.h > 0 {
            self.command_list.push(Command::Rect { rect, color });
        }
        Ok(())
    }

    pub fn draw_box(&mut self, rect: Rect, color: Color) -> Result<()> {
        self.draw_rect(
            Rect::new(rect.x + 1, rect.y, rect.w - 2, 1),
            color,
        )?;
        self.draw_rect(
            Rect::new(rect.x + 1, rect.y + rect.h - 1, rect.w - 2, 1),
            color,
        )?;
        self.draw_rect(Rect::new(rect.x, rect.y, 1, rect.h), color)?;
        self.draw_rect(
            Rect::new(rect.x + rect.w - 1, rect.y, 1, rect.h),
            color,
        )?;
        Ok(())
    }

    pub fn draw_text(&mut self, font: Font, text: &str, pos: Vec2, color: Color) -> Result<()> {
        let w = self.fonts.text_width(font, text);
        let h = self.fonts.text_height(font);
        let rect = Rect::new(pos.x, pos.y, w, h);
        let clipped = self.check_clip(rect)?;

        if clipped == ClipResult::All {
            return Ok(());
        }
        if clipped == ClipResult::Part {
            self.set_clip(self.get_clip_rect()?);
        }

        self.command_list.push(Command::Text {
            font,
            pos,
            color,
            text: text.to_owned(),
        });

        // Reset clipping if it was set
        if clipped != ClipResult::None {
            self.set_clip(UNCLIPPED_RECT);
        }

        Ok(())
    }

    pub fn draw_icon(&mut self, id: Icon, rect: Rect, color: Color) -> Result<()> {
        let clipped = self.check_clip(rect)?;

        if clipped == ClipResult::All {
            return Ok(());
        }
        if clipped == ClipResult::Part {
            self.set_clip(self.get_clip_rect()?);
        }

        self.command_list.push(Command::Icon { rect, id, color });

        if clipped != ClipResult::None {
            self.set_clip(UNCLIPPED_RECT);
        }

        Ok(())
    }

    /// Draw a standard frame (filled rect + optional border).
    pub fn draw_frame(&mut self, rect: Rect, colorid: ColorId) -> Result<()> {
        self.draw_rect(rect, self.style.colors[colorid as usize])?;

        // Scrollbars and title backgrounds don't get borders.
        if matches!(
            colorid,
            ColorId::ScrollBase | ColorId::ScrollThumb | ColorId::TitleBg
        ) {
            return Ok(());
        }

        let border = self.style.colors[ColorId::Border as usize];
        if border.a > 0 {
            self.draw_box(rect.expand(1), border)?;
        }
        Ok(())
    }

    // ========================================================================
    // Command list — iteration
    // ========================================================================

    /// Iterate through the command list, skipping `Jump` commands transparently.
    ///
    /// Pass `idx = &mut 0` to start a new iteration. Returns `Some(&Command)`
    /// for each non-jump command. Returns `None` when the end is reached.
    pub fn next_command(&self, idx: &mut usize) -> Option<&Command> {
        let list = &self.command_list;
        while *idx < list.len() {
            match &list[*idx] {
                Command::Jump { dst } => {
                    *idx = *dst;
                }
                _ => {
                    let current = *idx;
                    *idx += 1;
                    return Some(&list[current]);
                }
            }
        }
        None
    }

    // ========================================================================
    // Layout
    // ========================================================================

    const NEXT_TYPE_RELATIVE: i32 = 1;
    const NEXT_TYPE_ABSOLUTE: i32 = 2;

    fn push_layout(&mut self, body: Rect, scroll: Vec2) -> Result<()> {
        if self.layout_stack.len() >= LAYOUTSTACK_SIZE {
            return Err(Error::StackOverflow("layout_stack"));
        }
        let layout = Layout {
            body: Rect::new(
                body.x - scroll.x,
                body.y - scroll.y,
                body.w,
                body.h,
            ),
            max: Vec2::new(-0x1000000, -0x1000000),
            ..Default::default()
        };
        self.layout_stack.push(layout);
        self.layout_row(1, &[0], 0)?;
        Ok(())
    }

    fn get_layout(&self) -> Result<&Layout> {
        self.layout_stack
            .last()
            .ok_or(Error::StackUnderflow("layout_stack"))
    }

    fn get_layout_mut(&mut self) -> Result<&mut Layout> {
        self.layout_stack
            .last_mut()
            .ok_or(Error::StackUnderflow("layout_stack"))
    }

    fn pop_container_internal(&mut self) -> Result<()> {
        let cnt_idx = self.get_current_container()?;
        let layout = self.get_layout()?;
        let content_size = Vec2::new(
            layout.max.x - layout.body.x,
            layout.max.y - layout.body.y,
        );
        self.container_pool.containers[cnt_idx].content_size = content_size;
        self.container_stack
            .pop()
            .ok_or(Error::StackUnderflow("container_stack"))?;
        self.layout_stack
            .pop()
            .ok_or(Error::StackUnderflow("layout_stack"))?;
        self.pop_id()?;
        Ok(())
    }

    pub fn layout_begin_column(&mut self) -> Result<()> {
        let next = self.layout_next()?;
        self.push_layout(next, Vec2::new(0, 0))
    }

    pub fn layout_end_column(&mut self) -> Result<()> {
        let child = self
            .layout_stack
            .pop()
            .ok_or(Error::StackUnderflow("layout_stack"))?;
        let parent = self.get_layout_mut()?;

        parent.position.x = parent
            .position
            .x
            .max(child.position.x + child.body.x - parent.body.x);
        parent.next_row = parent
            .next_row
            .max(child.next_row + child.body.y - parent.body.y);
        parent.max.x = parent.max.x.max(child.max.x);
        parent.max.y = parent.max.y.max(child.max.y);

        Ok(())
    }

    pub fn layout_rown<const N: usize>(&mut self, widths: &[i32; N], height: i32) -> Result<()> {
        self.layout_row(N as i32, widths, height)
    }

    pub fn layout_row(&mut self, items: i32, widths: &[i32], height: i32) -> Result<()> {
        let layout = self.get_layout_mut()?;
        if !widths.is_empty() {
            if items as usize > MAX_WIDTHS {
                return Err(Error::TooManyWidths);
            }
            let n = items as usize;
            layout.widths[..n].copy_from_slice(widths);
        }
        layout.items = items;
        layout.position = Vec2::new(layout.indent, layout.next_row);
        layout.size.y = height;
        layout.item_index = 0;
        Ok(())
    }

    pub fn layout_width(&mut self, width: i32) -> Result<()> {
        self.get_layout_mut()?.size.x = width;
        Ok(())
    }

    pub fn layout_height(&mut self, height: i32) -> Result<()> {
        self.get_layout_mut()?.size.y = height;
        Ok(())
    }

    pub fn layout_set_next(&mut self, r: Rect, relative: bool) -> Result<()> {
        let layout = self.get_layout_mut()?;
        layout.next = r;
        layout.next_type = if relative {
            Self::NEXT_TYPE_RELATIVE
        } else {
            Self::NEXT_TYPE_ABSOLUTE
        };
        Ok(())
    }

    pub fn layout_next(&mut self) -> Result<Rect> {
        let style_padding = self.style.padding;
        let style_spacing = self.style.spacing;
        let default_size = self.style.size;

        // Check if we need a new row BEFORE taking a long-lived mutable borrow.
        let need_new_row = {
            let layout = self.layout_stack.last().ok_or(Error::StackUnderflow("layout_stack"))?;
            layout.next_type == 0 && layout.item_index == layout.items
        };
        if need_new_row {
            let (items, size_y) = {
                let layout = self.layout_stack.last().ok_or(Error::StackUnderflow("layout_stack"))?;
                (layout.items, layout.size.y)
            };
            self.layout_row(items, &[], size_y)?;
        }

        // Now take the mutable borrow for the rest of the function.
        let layout = self.get_layout_mut()?;
        let res;

        if layout.next_type != 0 {
            // Handle rect set by `layout_set_next`
            let typ = layout.next_type;
            layout.next_type = 0;
            res = layout.next;
            if typ == Self::NEXT_TYPE_ABSOLUTE {
                self.last_rect = res;
                return Ok(res);
            }
        } else {
            // Position
            let mut x = layout.position.x;
            let mut y = layout.position.y;

            // Size
            let mut w = if layout.items > 0 {
                layout.widths[layout.item_index as usize]
            } else {
                layout.size.x
            };
            let mut h = layout.size.y;

            if w == 0 {
                w = default_size.x + style_padding * 2;
            }
            if h == 0 {
                h = default_size.y + style_padding * 2;
            }
            if w < 0 {
                w += layout.body.w - x + 1;
            }
            if h < 0 {
                h += layout.body.h - y + 1;
            }

            layout.item_index += 1;

            // Update position for next item
            layout.position.x += w + style_spacing;
            layout.next_row = layout.next_row.max(y + h + style_spacing);

            // Apply body offset
            x += layout.body.x;
            y += layout.body.y;

            res = Rect::new(x, y, w, h);
        }

        // Update max position
        self.last_rect = res;
        {
            let layout = self.get_layout_mut()?;
            layout.max.x = layout.max.x.max(res.x + res.w);
            layout.max.y = layout.max.y.max(res.y + res.h);
        }
        Ok(res)
    }

    // ========================================================================
    // Internal container helpers
    // ========================================================================

    /// Check whether we are currently inside the hover root container chain.
    fn in_hover_root(&self) -> Result<bool> {
        let hr = match self.hover_root {
            Some(hr) => hr,
            None => return Ok(false),
        };
        for &idx in self.container_stack.iter().rev() {
            if idx == hr {
                return Ok(true);
            }
            // Only root containers have their `head_idx` set; stop if we hit
            // the current root container.
            if self.container_pool.containers[idx].head_idx.is_some() {
                break;
            }
        }
        Ok(false)
    }

    /// Get or create a container by id with the given options.
    /// Returns `Ok(None)` if the container was not found and `CLOSED` is set
    /// (matching C behaviour where `get_container` returns NULL).
    fn get_container_by_id(&mut self, id: Id, opt: Opt) -> Result<Option<usize>> {
        // Try to find existing container
        if let Some(idx) = self.container_pool.get(id) {
            if self.container_pool.containers[idx].open || !opt.contains(Opt::CLOSED) {
                self.container_pool.update(self.frame, idx);
            }
            return Ok(Some(idx));
        }
        if opt.contains(Opt::CLOSED) {
            return Ok(None);
        }
        // Init new container
        let idx = self.container_pool.init(self.frame, id)?;
        self.container_pool.containers[idx] = Container {
            open: true,
            ..Default::default()
        };
        self.bring_to_front(idx);
        Ok(Some(idx))
    }

    /// Begin a root container (window / popup).
    fn begin_root_container(&mut self, cnt_idx: usize) -> Result<()> {
        if self.container_stack.len() >= CONTAINERSTACK_SIZE {
            return Err(Error::StackOverflow("container_stack"));
        }
        self.container_stack.push(cnt_idx);
        self.root_list.push(cnt_idx);

        // Push head jump command
        let head_idx = self.push_jump(0);
        self.container_pool.containers[cnt_idx].head_idx = Some(head_idx);

        // Set as hover root if the mouse overlaps this container and it has a
        // higher zindex than the current hover root.
        let cnt_rect = self.container_pool.containers[cnt_idx].rect;
        if cnt_rect.contains(self.mouse_pos) {
            let cnt_z = self.container_pool.containers[cnt_idx].zindex;
            let set = match self.next_hover_root {
                None => true,
                Some(hr) => cnt_z > self.container_pool.containers[hr].zindex,
            };
            if set {
                self.next_hover_root = Some(cnt_idx);
            }
        }

        // Reset clipping for root containers so nested root containers aren't
        // clipped to the outer one.
        if self.clip_stack.len() >= CLIPSTACK_SIZE {
            return Err(Error::StackOverflow("clip_stack"));
        }
        self.clip_stack.push(UNCLIPPED_RECT);

        Ok(())
    }

    /// End a root container.
    fn end_root_container(&mut self) -> Result<()> {
        let cnt_idx = self.get_current_container()?;

        // Push tail jump command
        let tail_idx = self.push_jump(0);
        self.container_pool.containers[cnt_idx].tail_idx = Some(tail_idx);

        // Head jumps past all the container's commands (to the end of the list
        // for now; will be fixed in `end()`).
        let head_idx = self.container_pool.containers[cnt_idx]
            .head_idx
            .ok_or(Error::MissingHeadIndex)?;
        self.command_list[head_idx] = Command::Jump {
            dst: self.command_list.len(),
        };

        // Pop base clip rect and container
        self.clip_stack
            .pop()
            .ok_or(Error::StackUnderflow("clip_stack"))?;
        self.pop_container_internal()?;
        Ok(())
    }

    fn push_container_body(&mut self, cnt_idx: usize, mut body: Rect, opt: Opt) -> Result<()> {
        if !opt.contains(Opt::NOSCROLL) {
            self.scrollbars(cnt_idx, &mut body)?;
        }
        let inner_body = body.expand(-self.style.padding);
        let scroll = self.container_pool.containers[cnt_idx].scroll;
        self.push_layout(inner_body, scroll)?;
        self.container_pool.containers[cnt_idx].body = body;
        Ok(())
    }

    // ========================================================================
    // Scrollbars
    // ========================================================================

    /// Internal scrollbar helper.  `vertical` selects which axis to scroll:
    /// - `true`  → vertical scrollbar   (axis = y, size_axis = h)
    /// - `false` → horizontal scrollbar (axis = x, size_axis = w)
    fn scrollbar(
        &mut self,
        cnt_idx: usize,
        body: &Rect,
        content_size: Vec2,
        vertical: bool,
    ) -> Result<()> {
        let (body_size, content_size_axis, _body_pos_axis, _body_pos_other, body_size_other) =
            if vertical {
                (body.h, content_size.y, body.y, body.x, body.w)
            } else {
                (body.w, content_size.x, body.x, body.y, body.h)
            };

        let maxscroll = content_size_axis - body_size;

        if maxscroll > 0 && body_size > 0 && body_size_other > 0 {
            // Build id string for scrollbar identification
            let id_str = if vertical { "!scrollbary" } else { "!scrollbarx" };
            let id = self.get_id(id_str.as_bytes());

            // Scrollbar base rect
            let scrollbar_size = self.style.scrollbar_size;
            let base = if vertical {
                Rect::new(body.x + body.w, body.y, scrollbar_size, body.h)
            } else {
                Rect::new(body.x, body.y + body.h, body.w, scrollbar_size)
            };

            // Handle input
            self.update_control(id, base, Opt::empty())?;

            if self.focus == id && self.mouse_down == MouseBtn::LEFT {
                let delta = if vertical {
                    self.mouse_delta.y
                } else {
                    self.mouse_delta.x
                };
                let cnt = &mut self.container_pool.containers[cnt_idx];
                if vertical {
                    cnt.scroll.y += delta * content_size_axis / base.h;
                } else {
                    cnt.scroll.x += delta * content_size_axis / base.w;
                }
            }

            // Clamp scroll
            {
                let cnt = &mut self.container_pool.containers[cnt_idx];
                if vertical {
                    cnt.scroll.y = cnt.scroll.y.clamp(0, maxscroll);
                } else {
                    cnt.scroll.x = cnt.scroll.x.clamp(0, maxscroll);
                }
            }

            // Draw base
            self.draw_frame(base, ColorId::ScrollBase)?;

            // Draw thumb
            let thumb_size = {
                let cnt = &self.container_pool.containers[cnt_idx];
                let scroll_val = if vertical { cnt.scroll.y } else { cnt.scroll.x };
                let cs_val = if vertical { content_size.y } else { content_size.x };

                let thumb_h = self
                    .style
                    .thumb_size
                    .max((body_size as i64 * body_size as i64 / cs_val as i64) as i32);
                let thumb_pos = if maxscroll > 0 {
                    (scroll_val as i64 * (body_size - thumb_h) as i64 / maxscroll as i64) as i32
                } else {
                    0
                };

                if vertical {
                    Rect::new(base.x, base.y + thumb_pos, base.w, thumb_h)
                } else {
                    Rect::new(base.x + thumb_pos, base.y, thumb_h, base.h)
                }
            };

            self.draw_frame(thumb_size, ColorId::ScrollThumb)?;

            // Set this as the scroll target if mouse is over the body
            if self.mouse_over(*body)? {
                self.scroll_target = Some(cnt_idx);
            }
        } else {
            // Content fits — reset scroll
            let cnt = &mut self.container_pool.containers[cnt_idx];
            if vertical {
                cnt.scroll.y = 0;
            } else {
                cnt.scroll.x = 0;
            }
        }

        Ok(())
    }

    fn scrollbars(&mut self, cnt_idx: usize, body: &mut Rect) -> Result<()> {
        let sz = self.style.scrollbar_size;
        let mut cs = self.container_pool.containers[cnt_idx].content_size;
        cs.x += self.style.padding * 2;
        cs.y += self.style.padding * 2;

        self.push_clip_rect(*body)?;

        // Make room for scrollbars
        if cs.y > body.h {
            body.w -= sz;
        }
        if cs.x > body.w {
            body.h -= sz;
        }

        // Vertical + horizontal
        self.scrollbar(cnt_idx, body, cs, true)?;
        self.scrollbar(cnt_idx, body, cs, false)?;

        self.pop_clip_rect()?;

        Ok(())
    }

    // ========================================================================
    // Low-level control helpers
    // ========================================================================

    pub fn draw_control_frame(
        &mut self,
        id: Id,
        rect: Rect,
        colorid: ColorId,
        opt: Opt,
    ) -> Result<()> {
        if opt.contains(Opt::NOFRAME) {
            return Ok(());
        }
        let color_offset = if self.focus == id {
            2
        } else if self.hover == id {
            1
        } else {
            0
        };
        // Map ColorId to the base color + offset
        let actual = match colorid {
            ColorId::Button => match color_offset {
                2 => ColorId::ButtonFocus,
                1 => ColorId::ButtonHover,
                _ => ColorId::Button,
            },
            ColorId::Base => match color_offset {
                2 => ColorId::BaseFocus,
                1 => ColorId::BaseHover,
                _ => ColorId::Base,
            },
            _ => colorid,
        };
        self.draw_frame(rect, actual)
    }

    pub fn draw_control_text(
        &mut self,
        text: &str,
        rect: Rect,
        colorid: ColorId,
        opt: Opt,
    ) -> Result<()> {
        let font = self.style.font;
        let tw = self.fonts.text_width(font, text);
        self.push_clip_rect(rect)?;

        let pos_y = rect.y + (rect.h - self.fonts.text_height(font)) / 2;
        let pos_x = if opt.contains(Opt::ALIGNCENTER) {
            rect.x + (rect.w - tw) / 2
        } else if opt.contains(Opt::ALIGNRIGHT) {
            rect.x + rect.w - tw - self.style.padding
        } else {
            rect.x + self.style.padding
        };

        self.draw_text(font, text, Vec2::new(pos_x, pos_y), self.style.colors[colorid as usize])?;
        self.pop_clip_rect()?;
        Ok(())
    }

    pub fn mouse_over(&self, rect: Rect) -> Result<bool> {
        Ok(rect.contains(self.mouse_pos)
            && self.get_clip_rect()?.contains(self.mouse_pos)
            && self.in_hover_root()?)
    }

    pub fn update_control(&mut self, id: Id, rect: Rect, opt: Opt) -> Result<()> {
        let mouseover = self.mouse_over(rect)?;

        if self.focus == id {
            self.updated_focus = true;
        }
        if opt.contains(Opt::NOINTERACT) {
            return Ok(());
        }
        if mouseover && self.mouse_down.is_empty() {
            self.hover = id;
        }

        if self.focus == id {
            if !self.mouse_pressed.is_empty() && !mouseover {
                self.set_focus(0);
            }
            if self.mouse_down.is_empty() && !opt.contains(Opt::HOLDFOCUS) {
                self.set_focus(0);
            }
        }

        if self.hover == id {
            if !self.mouse_pressed.is_empty() {
                self.set_focus(id);
            } else if !mouseover {
                self.hover = 0;
            }
        }

        Ok(())
    }

    // ========================================================================
    // Widget: Text (word-wrapped paragraph)
    // ========================================================================

    pub fn text(&mut self, text: &str) -> Result<()> {
        let font = self.style.font;
        let color = self.style.colors[ColorId::Text as usize];
        let line_height = self.fonts.text_height(font);

        self.layout_begin_column()?;
        self.layout_row(1, &[-1], line_height)?;

        let bytes = text.as_bytes();
        let len = bytes.len();
        let mut p: usize = 0; // current byte position

        loop {
            let r = self.layout_next()?;
            let mut w: i32 = 0;
            let start = p;
            let mut end = p;

            // Accumulate words that fit on this line
            loop {
                // Scan to next space or newline
                let word_start = p;
                while p < len && bytes[p] != b' ' && bytes[p] != b'\n' {
                    p += 1;
                }

                // Measure word
                w += self.fonts.text_width(font, &text[word_start..p]);

                // Word doesn't fit AND we already have text on this line → rewind
                if w > r.w && end != start {
                    break;
                }

                // Include separator
                if p < len {
                    w += self.fonts.text_width(font, &text[p..=p]);
                    end = p; // end = separator position
                    p += 1;  // move past separator
                } else {
                    end = p; // end of string
                }

                // Break on newline or end of string
                if end >= len || bytes[end] == b'\n' {
                    break;
                }
            }

            // Draw: `end` is the byte index of the trailing separator
            // (or `len` if at end of string). The draw is exclusive of
            // the separator — matching C's `draw_text(ctx, font, start, end - start, ...)`.
            self.draw_text(
                font,
                &text[start..end],
                Vec2::new(r.x, r.y),
                color,
            )?;

            // Advance past the trailing separator for the next line.
            p = (end + 1).min(len);
            if p >= len {
                break;
            }
        }

        self.layout_end_column()?;
        Ok(())
    }

    // ========================================================================
    // Widget: Label
    // ========================================================================

    pub fn label(&mut self, text: &str) -> Result<()> {
        let r = self.layout_next()?;
        self.draw_control_text(text, r, ColorId::Text, Opt::empty())
    }

    // ========================================================================
    // Widget: Button
    // ========================================================================

    pub fn button_ex(&mut self, label: &str, icon: Option<Icon>, opt: Opt) -> Result<Res> {
        let mut res = Res::empty();
        let id = if !label.is_empty() {
            self.get_id(label.as_bytes())
        } else {
            let icon_val = icon.map(|i| i as i32).unwrap_or(0);
            self.get_id(&icon_val.to_ne_bytes())
        };
        let r = self.layout_next()?;
        self.update_control(id, r, opt)?;

        // Handle click
        if self.mouse_pressed == MouseBtn::LEFT && self.focus == id {
            res |= Res::SUBMIT;
        }

        // Draw
        self.draw_control_frame(id, r, ColorId::Button, opt)?;
        if !label.is_empty() {
            self.draw_control_text(label, r, ColorId::Text, opt)?;
        }
        if let Some(icon) = icon {
            self.draw_icon(icon, r, self.style.colors[ColorId::Text as usize])?;
        }

        Ok(res)
    }

    // ========================================================================
    // Widget: Checkbox
    // ========================================================================

    pub fn checkbox(&mut self, label: &str, state: &mut bool) -> Result<Res> {
        let mut res = Res::empty();
        let id = self.get_id(&(state as *const _ as usize).to_ne_bytes());
        let r = self.layout_next()?;
        let box_rect = Rect::new(r.x, r.y, r.h, r.h);

        self.update_control(id, r, Opt::empty())?;

        // Handle click
        if self.mouse_pressed == MouseBtn::LEFT && self.focus == id {
            res |= Res::CHANGE;
            *state = !*state;
        }

        // Draw
        self.draw_control_frame(id, box_rect, ColorId::Base, Opt::empty())?;
        if *state {
            self.draw_icon(Icon::Check, box_rect, self.style.colors[ColorId::Text as usize])?;
        }

        let label_rect = Rect::new(r.x + box_rect.w, r.y, r.w - box_rect.w, r.h);
        self.draw_control_text(label, label_rect, ColorId::Text, Opt::empty())?;

        Ok(res)
    }

    // ========================================================================
    // Widget: Textbox (raw)
    // ========================================================================

    pub fn textbox_raw(&mut self, buf: &mut String, id: Id, r: Rect, opt: Opt) -> Result<Res> {
        let mut res = Res::empty();
        self.update_control(id, r, opt | Opt::HOLDFOCUS)?;

        if self.focus == id {
            // Handle text input
            if !self.input_text.is_empty() {
                buf.push_str(&self.input_text);
                res |= Res::CHANGE;
            }

            // Handle backspace
            if self.key_pressed.contains(Key::BACKSPACE) && !buf.is_empty() {
                buf.pop();
                // Also remove continuation bytes (0x80-0xBF = 10xxxxxx)
                while !buf.is_empty() {
                    let last = buf.as_bytes()[buf.len() - 1];
                    if last & 0xC0 == 0x80 {
                        buf.pop();
                    } else {
                        break;
                    }
                }
                res |= Res::CHANGE;
            }

            // Handle return/enter
            if self.key_pressed.contains(Key::RETURN) {
                self.set_focus(0);
                res |= Res::SUBMIT;
            }
        }

        // Draw
        self.draw_control_frame(id, r, ColorId::Base, opt)?;

        if self.focus == id {
            let color = self.style.colors[ColorId::Text as usize];
            let font = self.style.font;
            let textw = self.fonts.text_width(font, buf);
            let texth = self.fonts.text_height(font);
            let ofx = r.w - self.style.padding - textw - 1;
            let textx = r.x + ofx.min(self.style.padding);
            let texty = r.y + (r.h - texth) / 2;

            self.push_clip_rect(r)?;
            self.draw_text(font, buf, Vec2::new(textx, texty), color)?;
            // Draw cursor
            self.draw_rect(
                Rect::new(textx + textw, texty, 1, texth),
                color,
            )?;
            self.pop_clip_rect()?;
        } else {
            self.draw_control_text(buf, r, ColorId::Text, opt)?;
        }

        Ok(res)
    }

    pub fn textbox_ex(&mut self, buf: &mut String, opt: Opt) -> Result<Res> {
        let ptr_addr = buf as *const String as usize;
        let id = self.get_id(&ptr_addr.to_ne_bytes());
        let r = self.layout_next()?;
        self.textbox_raw(buf, id, r, opt)
    }

    // ========================================================================
    // Widget: Number textbox (internal — shift+click to edit)
    // ========================================================================

    fn number_textbox(&mut self, value: &mut Real, r: Rect, id: Id) -> Result<bool> {
        if self.mouse_pressed == MouseBtn::LEFT
            && self.key_down.contains(Key::SHIFT)
            && self.hover == id
        {
            self.number_edit = id;
            self.number_edit_buf = format!("{value:.3}");
        }

        if self.number_edit == id {
            let mut edit_buf = std::mem::take(&mut self.number_edit_buf);
            let res = self.textbox_raw(&mut edit_buf, id, r, Opt::empty())?;
            self.number_edit_buf = edit_buf;

            if res.contains(Res::SUBMIT) || self.focus != id {
                if let Ok(v) = self.number_edit_buf.parse::<Real>() {
                    *value = v;
                }
                self.number_edit = 0;
            } else {
                return Ok(true); // still editing
            }
        }
        Ok(false) // not editing
    }

    // ========================================================================
    // Widget: Slider
    // ========================================================================

    pub fn slider_ex(
        &mut self,
        value: &mut Real,
        low: Real,
        high: Real,
        step: Real,
        fmt: &str,
        opt: Opt,
    ) -> Result<Res> {
        let mut res = Res::empty();
        let mut v = *value;
        let last = v;
        let id = self.get_id(&(value as *const _ as usize).to_ne_bytes());
        let base = self.layout_next()?;

        // Handle text input mode (shift+click)
        if self.number_textbox(&mut v, base, id)? {
            return Ok(res);
        }

        self.update_control(id, base, opt)?;

        // Handle mouse drag
        if self.focus == id
            && (self.mouse_down | self.mouse_pressed) == MouseBtn::LEFT
        {
            v = low + (self.mouse_pos.x - base.x) as Real * (high - low) / base.w as Real;
            if step > 0.0 {
                v = ((v + step / 2.0) / step).trunc() * step;
            }
        }

        // Clamp and store
        v = v.clamp(low, high);
        *value = v;
        if last != v {
            res |= Res::CHANGE;
        }

        // Draw base
        self.draw_control_frame(id, base, ColorId::Base, opt)?;

        // Draw thumb
        let thumb_w = self.style.thumb_size;
        let thumb_x = if high != low {
            ((v - low) * (base.w - thumb_w) as Real / (high - low)) as i32
        } else {
            0
        };
        let thumb = Rect::new(base.x + thumb_x, base.y, thumb_w, base.h);
        self.draw_control_frame(id, thumb, ColorId::Button, opt)?;

        // Draw text
        let text = formatted_real(*value, fmt);
        self.draw_control_text(&text, base, ColorId::Text, opt)?;

        Ok(res)
    }

    // ========================================================================
    // Widget: Number (draggable)
    // ========================================================================

    pub fn number_ex(
        &mut self,
        value: &mut Real,
        step: Real,
        fmt: &str,
        opt: Opt,
    ) -> Result<Res> {
        let mut res = Res::empty();
        let id = self.get_id(&(value as *const _ as usize).to_ne_bytes());
        let base = self.layout_next()?;
        let last = *value;

        // Handle text input mode
        if self.number_textbox(value, base, id)? {
            return Ok(res);
        }

        self.update_control(id, base, opt)?;

        // Handle mouse drag
        if self.focus == id && self.mouse_down == MouseBtn::LEFT {
            *value += self.mouse_delta.x as Real * step;
        }

        if *value != last {
            res |= Res::CHANGE;
        }

        // Draw
        self.draw_control_frame(id, base, ColorId::Base, opt)?;
        let text = formatted_real(*value, fmt);
        self.draw_control_text(&text, base, ColorId::Text, opt)?;

        Ok(res)
    }

    // ========================================================================
    // Widget: Header / TreeNode (internal header helper)
    // ========================================================================

    fn header_internal(&mut self, label: &str, is_treenode: bool, opt: Opt) -> Result<Res> {
        let id = self.get_id(label.as_bytes());
        let idx = self.treenode_pool.get(id);

        self.layout_row(1, &[-1], 0)?;

        let active = idx.is_some();
        let expanded = if opt.contains(Opt::EXPANDED) {
            !active
        } else {
            active
        };

        let r = self.layout_next()?;
        self.update_control(id, r, Opt::empty())?;

        // Toggle on click
        let new_active =
            active ^ (self.mouse_pressed == MouseBtn::LEFT && self.focus == id);

        // Update pool ref
        if let Some(idx) = idx {
            if new_active {
                self.treenode_pool.update(self.frame, idx);
            } else {
                self.treenode_pool.clear(idx);
            }
        } else if new_active {
            self.treenode_pool.init(self.frame, id)?;
        }

        // Draw
        if is_treenode {
            if self.hover == id {
                self.draw_frame(r, ColorId::ButtonHover)?;
            }
        } else {
            self.draw_control_frame(id, r, ColorId::Button, Opt::empty())?;
        }

        self.draw_icon(
            if expanded {
                Icon::Expanded
            } else {
                Icon::Collapsed
            },
            Rect::new(r.x, r.y, r.h, r.h),
            self.style.colors[ColorId::Text as usize],
        )?;

        let label_r = Rect::new(
            r.x + r.h - self.style.padding,
            r.y,
            r.w - (r.h - self.style.padding),
            r.h,
        );
        self.draw_control_text(label, label_r, ColorId::Text, Opt::empty())?;

        if expanded {
            Ok(Res::ACTIVE)
        } else {
            Ok(Res::empty())
        }
    }

    pub fn header_ex(&mut self, label: &str, opt: Opt) -> Result<Res> {
        self.header_internal(label, false, opt)
    }

    pub fn begin_treenode_ex(&mut self, label: &str, opt: Opt) -> Result<Res> {
        let res = self.header_internal(label, true, opt)?;
        // Always push state so that end_treenode() — which is called
        // unconditionally by the Frame API — always has matching state
        // to clean up.  This fixes a bug where a collapsed inner treenode
        // inside an active outer treenode would steal the outer's depth,
        // indent, and id-stack entry, corrupting sibling layout.
        self.get_layout_mut()?.indent += self.style.indent;
        self.id_stack.push(self.last_id);
        self.treenode_depth += 1;
        Ok(res)
    }

    pub fn end_treenode(&mut self) -> Result<()> {
        if self.treenode_depth == 0 {
            return Ok(());
        }
        self.treenode_depth -= 1;
        self.get_layout_mut()?.indent -= self.style.indent;
        self.pop_id()
    }

    // ========================================================================
    // Widget: Window
    // ========================================================================

    pub fn begin_window_ex(
        &mut self,
        title: &str,
        rect: Rect,
        opt: Opt,
    ) -> Result<Res> {
        let id = self.get_id(title.as_bytes());
        let cnt_idx = match self.get_container_by_id(id, opt)? {
            Some(idx) => idx,
            None => return Ok(Res::empty()),
        };

        {
            let cnt = &self.container_pool.containers[cnt_idx];
            if !cnt.open {
                return Ok(Res::empty());
            }
        }

        self.push_id(title.as_bytes())?;

        // Set initial rect if this is a new window
        if self.container_pool.containers[cnt_idx].rect.w == 0 {
            self.container_pool.containers[cnt_idx].rect = rect;
        }

        self.begin_root_container(cnt_idx)?;
        let win_rect = self.container_pool.containers[cnt_idx].rect;
        let mut body = win_rect;

        // Draw window frame
        if !opt.contains(Opt::NOFRAME) {
            self.draw_frame(win_rect, ColorId::WindowBg)?;
        }

        // Title bar
        if !opt.contains(Opt::NOTITLE) {
            let mut tr = win_rect;
            tr.h = self.style.title_height;
            self.draw_frame(tr, ColorId::TitleBg)?;

            // Title text (draggable)
            {
                let title_id = self.get_id(b"!title");
                self.update_control(title_id, tr, opt)?;
                self.draw_control_text(title, tr, ColorId::TitleText, opt)?;

                if title_id == self.focus && self.mouse_down == MouseBtn::LEFT {
                    let cnt = &mut self.container_pool.containers[cnt_idx];
                    cnt.rect.x += self.mouse_delta.x;
                    cnt.rect.y += self.mouse_delta.y;
                }

                body.y += tr.h;
                body.h -= tr.h;

                // Close button
                if !opt.contains(Opt::NOCLOSE) {
                    let close_id = self.get_id(b"!close");
                    let close_r = Rect::new(tr.x + tr.w - tr.h, tr.y, tr.h, tr.h);
                    tr.w -= close_r.w;

                    self.draw_icon(
                        Icon::Close,
                        close_r,
                        self.style.colors[ColorId::TitleText as usize],
                    )?;
                    self.update_control(close_id, close_r, opt)?;

                    if self.mouse_pressed == MouseBtn::LEFT && close_id == self.focus {
                        self.container_pool.containers[cnt_idx].open = false;
                    }
                }
            }
        }

        self.push_container_body(cnt_idx, body, opt)?;

        // Resize handle
        if !opt.contains(Opt::NORESIZE) {
            let sz = self.style.title_height;
            let resize_id = self.get_id(b"!resize");
            let resize_r = Rect::new(
                win_rect.x + win_rect.w - sz,
                win_rect.y + win_rect.h - sz,
                sz,
                sz,
            );
            self.update_control(resize_id, resize_r, opt)?;

            if resize_id == self.focus && self.mouse_down == MouseBtn::LEFT {
                let cnt = &mut self.container_pool.containers[cnt_idx];
                cnt.rect.w = 96.max(cnt.rect.w + self.mouse_delta.x);
                cnt.rect.h = 64.max(cnt.rect.h + self.mouse_delta.y);
            }
        }

        // Auto-size to content
        if opt.contains(Opt::AUTOSIZE) {
            let layout_body = self.get_layout()?.body;
            let cnt = &self.container_pool.containers[cnt_idx];
            let new_w = cnt.content_size.x + (cnt.rect.w - layout_body.w);
            let new_h = cnt.content_size.y + (cnt.rect.h - layout_body.h);
            let cnt_mut = &mut self.container_pool.containers[cnt_idx];
            cnt_mut.rect.w = new_w;
            cnt_mut.rect.h = new_h;
        }

        // Close popup if clicked elsewhere
        if opt.contains(Opt::POPUP)
            && !self.mouse_pressed.is_empty()
            && self.hover_root != Some(cnt_idx)
        {
            self.container_pool.containers[cnt_idx].open = false;
        }

        self.push_clip_rect(self.container_pool.containers[cnt_idx].body)?;

        self.window_depth += 1;
        Ok(Res::ACTIVE)
    }

    pub fn end_window(&mut self) -> Result<()> {
        if self.window_depth == 0 {
            return Ok(());
        }
        self.window_depth -= 1;
        self.pop_clip_rect()?;
        self.end_root_container()
    }

    // ========================================================================
    // Widget: Popup
    // ========================================================================

    pub fn open_popup(&mut self, name: &str) -> Result<()> {
        let id = self.get_id(name.as_bytes());
        let cnt_idx = self
            .get_container_by_id(id, Opt::empty())?
            .ok_or(Error::ContainerNotFound(id))?;

        // Set as hover root so popup isn't closed in begin_window_ex
        self.hover_root = Some(cnt_idx);
        self.next_hover_root = Some(cnt_idx);

        let cnt = &mut self.container_pool.containers[cnt_idx];
        cnt.rect = Rect::new(self.mouse_pos.x, self.mouse_pos.y, 1, 1);
        cnt.open = true;
        // End mutable borrow on `cnt` before `bring_to_front` borrows `self` again.
        let _ = cnt;
        self.bring_to_front(cnt_idx);
        Ok(())
    }

    pub fn begin_popup(&mut self, name: &str) -> Result<Res> {
        let opt = Opt::POPUP
            | Opt::AUTOSIZE
            | Opt::NORESIZE
            | Opt::NOSCROLL
            | Opt::NOTITLE
            | Opt::CLOSED;
        self.begin_window_ex(name, Rect::new(0, 0, 0, 0), opt)
    }

    pub fn end_popup(&mut self) -> Result<()> {
        self.end_window()
    }

    // ========================================================================
    // Widget: Panel
    // ========================================================================

    pub fn begin_panel_ex(&mut self, name: &str, opt: Opt) -> Result<()> {
        self.push_id(name.as_bytes())?;
        let last_id = self.last_id;
        let cnt_idx = self
            .get_container_by_id(last_id, opt)?
            .ok_or(Error::ContainerNotFound(last_id))?;

        let panel_rect = self.layout_next()?;
        self.container_pool.containers[cnt_idx].rect = panel_rect;

        if !opt.contains(Opt::NOFRAME) {
            self.draw_frame(panel_rect, ColorId::PanelBg)?;
        }

        if self.container_stack.len() >= CONTAINERSTACK_SIZE {
            return Err(Error::StackOverflow("container_stack"));
        }
        self.container_stack.push(cnt_idx);
        self.push_container_body(cnt_idx, panel_rect, opt)?;
        self.push_clip_rect(self.container_pool.containers[cnt_idx].body)?;
        self.panel_depth += 1;
        Ok(())
    }

    pub fn end_panel(&mut self) -> Result<()> {
        if self.panel_depth == 0 {
            return Ok(());
        }
        self.panel_depth -= 1;
        self.pop_clip_rect()?;
        self.pop_container_internal()
    }

    // ========================================================================
    // Convenience wrappers (matching C macros)
    // ========================================================================

    pub fn button(&mut self, label: &str) -> Result<Res> {
        self.button_ex(label, None, Opt::ALIGNCENTER)
    }

    pub fn textbox(&mut self, buf: &mut String) -> Result<Res> {
        self.textbox_ex(buf, Opt::empty())
    }

    pub fn slider(
        &mut self,
        value: &mut Real,
        low: Real,
        high: Real,
    ) -> Result<Res> {
        self.slider_ex(value, low, high, 0.0, "%.2f", Opt::ALIGNCENTER)
    }

    pub fn number(&mut self, value: &mut Real, step: Real) -> Result<Res> {
        self.number_ex(value, step, "%.2f", Opt::ALIGNCENTER)
    }

    pub fn header(&mut self, label: &str) -> Result<Res> {
        self.header_ex(label, Opt::empty())
    }

    pub fn begin_treenode(&mut self, label: &str) -> Result<Res> {
        self.begin_treenode_ex(label, Opt::empty())
    }

    pub fn begin_window(&mut self, title: &str, rect: Rect) -> Result<Res> {
        self.begin_window_ex(title, rect, Opt::empty())
    }

    pub fn begin_panel(&mut self, name: &str) -> Result<()> {
        self.begin_panel_ex(name, Opt::empty())
    }
}

// ============================================================================
// Helper: format a Real with a C-style printf format string
// ============================================================================

fn formatted_real(value: Real, fmt: &str) -> String {
    // Handle common simple format strings
    if fmt == "%.2f" {
        format!("{value:.2}")
    } else if fmt == "%.3g" {
        format!("{value:.3}")
    } else if fmt.contains('f') {
        // Simple case: "%.Nf" → format with N decimal places
        if let Ok(precision) = fmt
            .trim_start_matches('%')
            .trim_start_matches('.')
            .trim_end_matches('f')
            .parse::<usize>()
        {
            format!("{value:.precision$}")
        } else {
            format!("{value}")
        }
    } else {
        format!("{value}")
    }
}
