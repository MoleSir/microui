# microui — Rust Immediate-Mode GUI 库使用指南

microui 是一个轻量级、无后端的即时模式（immediate-mode）GUI 库，由 C 语言原版 [microui](https://github.com/rxi/microui) 移植而来，并完全使用 Rust 重新设计。

## 目录

- [核心概念](#核心概念)
- [快速开始](#快速开始)
- [帧生命周期](#帧生命周期)
- [Widget 参考](#widget-参考)
- [布局系统](#布局系统)
- [输入处理](#输入处理)
- [命令列表与渲染](#命令列表与渲染)
- [后端模块](#后端模块)
- [错误处理](#错误处理)
- [完整示例](#完整示例)

---

## 核心概念

### 即时模式 GUI

microui 是一个**即时模式** UI 库。传统的"保留模式" GUI 会创建持久的 widget 对象树，而即时模式 GUI **每帧**都重新描述整个 UI。这带来几个优点：

- 没有 widget 生命周期管理的复杂性
- UI 状态自然地由应用数据驱动
- 代码即 UI —— UI 结构就是控制流

### 命令列表

microui **不直接渲染任何像素**。每一帧，用户的 UI 描述被翻译成一系列**绘图原语**（矩形、文本、图标、裁剪区域），存入命令列表。用户负责遍历命令列表，使用自己的渲染后端（raylib、wgpu、skia 等）来执行实际的绘制。

### ID 系统

microui 使用 FNV-1a 哈希链为每个 widget 生成唯一 ID，用于跟踪焦点、悬停和容器状态。ID 由 `push_id`/`pop_id` 栈管理，通常你不需要手动处理 —— widget 函数内部会自动生成 ID。

---

## 快速开始

### 安装

在 `Cargo.toml` 中添加：

```toml
[dependencies]
microui = { path = "." }

# 如果使用 raylib 后端：
# microui = { path = ".", features = ["raylib-backend"] }
```

### 第一步：实现 FontMetrics

microui 需要知道如何测量文本。你需要实现 `FontMetrics` trait：

```rust
use microui::{Font, FontMetrics};

struct MyFontMetrics;

impl FontMetrics for MyFontMetrics {
    fn text_width(&self, _font: Font, text: &str) -> i32 {
        // 使用你的渲染后端的文本测量函数
        text.len() as i32 * 8  // 简单估算：每个字符 8px
    }

    fn text_height(&self, _font: Font) -> i32 {
        16  // 字体行高
    }
}
```

> **提示**：如果你使用 raylib，可以直接使用内置的 `RaylibFontMetrics`，见[后端模块](#后端模块)。

### 第二步：创建 Context

```rust
use microui::Context;

let mut ctx = Context::new(Box::new(MyFontMetrics));
```

### 第三步：帧循环

```rust
loop {
    // 1. 将平台输入事件传入 microui
    ctx.input_mousemove(mouse_x, mouse_y);
    // ... 其他输入处理 ...

    // 2. 开始一帧
    ctx.begin();

    // 3. 定义 UI
    if ctx.begin_window("My Window", Rect::new(10, 10, 300, 200))?.contains(Res::ACTIVE) {
        if ctx.button("Click me!")?.contains(Res::SUBMIT) {
            println!("按钮被点击！");
        }
    }
    ctx.end_window()?;

    // 4. 结束帧，处理命令列表
    ctx.end()?;

    // 5. 遍历命令列表并渲染
    let mut idx = 0;
    while let Some(cmd) = ctx.next_command(&mut idx) {
        match cmd {
            Command::Rect { rect, color } => { /* 绘制矩形 */ }
            Command::Text { text, pos, color, .. } => { /* 绘制文本 */ }
            Command::Icon { id, rect, color } => { /* 绘制图标 */ }
            Command::Clip { rect } => { /* 设置裁剪区域 */ }
            Command::Jump { .. } => unreachable!(),
        }
    }
}
```

---

## 帧生命周期

每帧严格按以下顺序执行：

```
input_*()  →  begin()  →  [widget 调用]  →  end()  →  [遍历渲染命令]
```

### `begin()`

清除上一帧的命令列表和根容器列表，重置输入增量（鼠标移动量），滚动目标等。

### `end()` → `Result<()>`

- 检查所有栈是否已平衡（window/panel/treenode 是否正确关闭）
- 处理滚动输入
- 按 z-index 排序根容器
- 连接命令列表的跳转链
- 清除单帧输入状态（`mouse_pressed`、`key_pressed`、`input_text`）

**重要**：`end()` 返回 `Result`，你必须处理可能的错误（通常是栈不平衡）。

---

## Widget 参考

所有 widget 方法返回 `Result<Res, Error>`（或 `Result<(), Error>`）。`Res` 是一个 bitflags 类型：

| 标志 | 含义 |
|------|------|
| `Res::ACTIVE` | 容器（window/popup/treenode）处于活跃状态 |
| `Res::SUBMIT` | 按钮被点击、文本框按回车 |
| `Res::CHANGE` | 值发生了变化（checkbox、slider、textbox） |

### Window（窗口）

```rust
// 基础窗口
let res = ctx.begin_window("My Window", Rect::new(40, 40, 300, 200))?;
if res.contains(Res::ACTIVE) {
    // 窗口是打开的，在其中放置 widget
}
ctx.end_window()?;

// 带选项的窗口
use microui::Opt;
ctx.begin_window_ex("Panel", rect,
    Opt::NOTITLE | Opt::NORESIZE | Opt::NOSCROLL
)?;
```

窗口选项：

| 选项 | 效果 |
|------|------|
| `Opt::NOTITLE` | 无标题栏 |
| `Opt::NOCLOSE` | 无关闭按钮 |
| `Opt::NORESIZE` | 不可调整大小 |
| `Opt::NOSCROLL` | 无滚动条 |
| `Opt::NOFRAME` | 无窗口边框/背景 |
| `Opt::AUTOSIZE` | 自动适应内容大小 |
| `Opt::POPUP` | 作为弹出窗口（点击外部关闭） |

### Button（按钮）

```rust
if ctx.button("Save")?.contains(Res::SUBMIT) {
    save_file();
}

// 带图标和选项
ctx.button_ex("Delete", Some(Icon::Close), Opt::empty())?;
```

### Label（标签）

```rust
ctx.label("Username:")?;
```

### Checkbox（复选框）

```rust
let mut checked = false;
if ctx.checkbox("Enable feature", &mut checked)?.contains(Res::CHANGE) {
    println!("切换到: {}", checked);
}
```

### Textbox（文本框）

```rust
let mut text = String::from("hello");
let res = ctx.textbox(&mut text)?;
if res.contains(Res::SUBMIT) {
    println!("用户输入: {}", text);
}
```

### Slider（滑块）

```rust
let mut volume: f32 = 0.5;
ctx.slider(&mut volume, 0.0, 1.0)?;

// 带步长和自定义格式
ctx.slider_ex(&mut volume, 0.0, 1.0, 0.1, "%.1f", Opt::empty())?;
```

按住 Shift 点击滑块可进入精确数值输入模式。

### Number（数值拖拽）

```rust
let mut value: f32 = 1.0;
ctx.number(&mut value, 0.1)?;
```

拖拽可增减数值，按住 Shift 点击可输入精确值。

### Text（段落文本）

```rust
ctx.text("这是一段很长的文本，会自动根据布局宽度换行。")?;
```

### TreeNode（树节点）

```rust
// 折叠/展开节点
if ctx.begin_treenode("Advanced Settings")?.contains(Res::ACTIVE) {
    ctx.label("Option 1")?;
    ctx.label("Option 2")?;
}
ctx.end_treenode()?;

// 默认展开
if ctx.begin_treenode_ex("Always Open", Opt::EXPANDED)?.contains(Res::ACTIVE) {
    // ...
}
ctx.end_treenode()?;
```

### Collapsing Header（折叠标题）

```rust
if ctx.header("Details")?.contains(Res::ACTIVE) {
    ctx.label("更多信息...")?;
}
```

### Panel（面板）

```rust
ctx.begin_panel("Sidebar")?;
ctx.button("Item 1")?;
ctx.button("Item 2")?;
ctx.end_panel()?;
```

Panel 与 Window 的区别：Panel 嵌入在父容器的布局流中，没有标题栏，不可拖动。

### Popup（弹出菜单）

```rust
// 先打开 popup（通常在按钮回调中）
ctx.open_popup("Context Menu")?;

// 然后在同一帧中定义 popup 内容
if ctx.begin_popup("Context Menu")?.contains(Res::ACTIVE) {
    if ctx.button("Copy")?.contains(Res::SUBMIT) { /* ... */ }
    if ctx.button("Paste")?.contains(Res::SUBMIT) { /* ... */ }
}
ctx.end_popup()?;
```

---

## 布局系统

microui 使用一个简单的**行布局**系统。每个容器内有一个布局栈，widget 按行排列。

### 基本行布局

```rust
ctx.begin_window("Layout Demo", Rect::new(10, 10, 300, 200))?;

// layout_row(items_per_row, widths, height)
// widths[i] = 每列的宽度，-1 表示填充剩余空间，0 表示使用默认大小
ctx.layout_row(3, &[80, -1, 60], 24)?;
ctx.label("Name:")?;     // 第 1 列，80px 宽
ctx.label("Value")?;     // 第 2 列，填充剩余空间
ctx.button("OK")?;       // 第 3 列，60px 宽

ctx.end_window()?;
```

### 布局控制

```rust
// 设置列的宽度
ctx.layout_width(200)?;

// 设置行的高度
ctx.layout_height(30)?;

// 手动设置下一个 widget 的位置
ctx.layout_set_next(Rect::new(x, y, w, h), false)?;

// 获取下一个自动布局位置
let r = ctx.layout_next()?;
```

### 列布局（自动换行）

```rust
ctx.layout_begin_column()?;
// 列内的 widget 自动垂直排列
ctx.button("Item 1")?;
ctx.button("Item 2")?;
ctx.button("Item 3")?;
ctx.layout_end_column()?;
```

### 负宽度

使用负宽度可以让列填满剩余空间：

```rust
// 两列等分：每列宽度 = (body.width - x) / 2
ctx.layout_row(2, &[-1, -1], 24)?;
```

---

## 输入处理

microui 不直接监听系统事件。你需要将平台的输入事件翻译后传入 Context：

```rust
// 鼠标
ctx.input_mousemove(x, y);
ctx.input_mousedown(x, y, MouseBtn::LEFT);
ctx.input_mouseup(x, y, MouseBtn::LEFT);
ctx.input_scroll(dx, dy);

// 键盘
ctx.input_keydown(Key::SHIFT);
ctx.input_keyup(Key::SHIFT);
ctx.input_keydown(Key::RETURN);
ctx.input_keydown(Key::BACKSPACE);

// 文本输入（UTF-8）
ctx.input_text("hello");
```

支持的鼠标按键：`MouseBtn::LEFT` | `RIGHT` | `MIDDLE`

支持的修饰键：`Key::SHIFT` | `CTRL` | `ALT` | `RETURN` | `BACKSPACE`

> **Raylib 用户**：使用 `handle_input(&mut rl, &mut ctx)` 自动完成所有输入映射。

---

## 命令列表与渲染

`ctx.end()` 执行后，命令列表中包含所有渲染指令。遍历命令列表进行绘制：

```rust
let mut idx = 0;
while let Some(cmd) = ctx.next_command(&mut idx) {
    match cmd {
        Command::Rect { rect, color } => {
            // 绘制填充矩形
        }
        Command::Text { font, pos, color, text } => {
            // 绘制文本
        }
        Command::Icon { id, rect, color } => {
            // 绘制图标（Close、Check、Collapsed、Expanded）
        }
        Command::Clip { rect } => {
            // 设置裁剪区域（BeginScissorMode）
        }
        Command::Jump { .. } => {
            // 内部跳转指令，next_command 已透明处理，不会出现
            unreachable!()
        }
    }
}
```

### 命令类型

| Command | 含义 |
|---------|------|
| `Rect { rect, color }` | 填充矩形 |
| `Text { font, pos, color, text }` | 文本 |
| `Icon { id, rect, color }` | 图标 |
| `Clip { rect }` | 设置裁剪矩形 |
| `Jump { dst }` | 跳转指令（内部使用，已被 `next_command` 透明跳过） |

### 裁剪

microui 使用裁剪矩形来确保 widget 不会绘制到容器边界之外。当遇到 `Clip` 命令时，后续绘制应被裁剪到该矩形内。

**重要**：用完后记得关闭裁剪模式（`EndScissorMode`）。

---

## 后端模块

microui 提供了可复用的后端实现，通过 Cargo feature 控制。

### `RenderingBackend` Trait

```rust
pub trait RenderingBackend {
    fn draw_rect(&mut self, rect: Rect, color: Color);
    fn draw_text(&mut self, font: Font, text: &str, pos: Vec2, color: Color);
    fn draw_icon(&mut self, id: Icon, rect: Rect, color: Color);
    fn begin_clip(&mut self, rect: Rect);
    fn end_clip(&mut self);

    // 默认实现：遍历命令列表并分发到上面的方法
    fn render(&mut self, ctx: &Context) { /* ... */ }
}
```

实现此 trait 即可支持任意渲染后端。

### Raylib 后端 (`raylib-backend` feature)

```toml
[dependencies]
microui = { path = ".", features = ["raylib-backend"] }
```

提供三个主要工具：

#### `RaylibFontMetrics`

内置的 `FontMetrics` 实现，使用 raylib 的 `MeasureText`：

```rust
let metrics = RaylibFontMetrics::new(20);  // 20px 字号
let mut ctx = Context::new(Box::new(metrics));
```

#### `RaylibBackend`

实现 `RenderingBackend`，可直接调用 `render()`：

```rust
let mut d = rl.begin_drawing(&thread);
d.clear_background(Color::DARKGRAY);

let mut backend = RaylibBackend::new(&mut d, 20);
backend.render(&ctx);  // 一次性渲染所有命令
```

#### `handle_input()`

一键处理所有 raylib 输入映射：

```rust
handle_input(&mut rl, &mut ctx);
// 自动处理：鼠标移动、三键、滚轮、Shift/Ctrl/Alt/Enter/Backspace、文本输入
```

### 实现自定义后端

```rust
use microui::backend::RenderingBackend;
use microui::{Rect, Color, Font, Icon, Vec2};

struct MyGpuBackend<'a> {
    encoder: &'a mut GpuEncoder,
    // ...
}

impl RenderingBackend for MyGpuBackend<'_> {
    fn draw_rect(&mut self, rect: Rect, color: Color) {
        // 提交 GPU 矩形绘制命令
    }

    fn draw_text(&mut self, font: Font, text: &str, pos: Vec2, color: Color) {
        // 提交 GPU 文本绘制命令
    }

    fn draw_icon(&mut self, id: Icon, rect: Rect, color: Color) {
        // 绘制图标（可简化为线段/三角形）
    }

    fn begin_clip(&mut self, rect: Rect) {
        // 开启裁剪
    }

    fn end_clip(&mut self) {
        // 关闭裁剪
    }
}
```

---

## 错误处理

microui 中的所有可能失败的方法都返回 `Result<T, microui::Error>`。

### 错误类型

| Error | 含义 |
|-------|------|
| `StackUnderflow(name)` | 栈下溢 —— pop 比 push 多 |
| `StackOverflow(name)` | 栈上溢 —— 超过最大容量 |
| `StackNotEmpty { name, remaining }` | 栈在 `end()` 时非空 —— 缺少对应的 end 调用 |
| `ContainerPoolExhausted` | 容器池耗尽 —— 同一帧中容器过多 |
| `TreeNodePoolExhausted` | 树节点池耗尽 |
| `ContainerNotFound(id)` | 未找到指定 ID 的容器 |
| `MissingHeadIndex` / `MissingTailIndex` | 根容器结构损坏 |
| `TooManyWidths` | `layout_row` 传入的宽度过多 |
| `NumberParseError` | 数值编辑缓冲区解析失败 |

### 惯用写法

```rust
use microui::Res;

fn ui_frame(ctx: &mut microui::Context) -> microui::Result<()> {
    ctx.begin();

    if ctx.begin_window("Demo", Rect::new(10, 10, 300, 200))?
        .contains(Res::ACTIVE)
    {
        ctx.layout_row(2, &[80, -1], 24)?;
        ctx.label("Button:")?;
        if ctx.button("Click")?.contains(Res::SUBMIT) {
            println!("clicked!");
        }
    }
    ctx.end_window()?;

    ctx.end()
}
```

使用 `?` 操作符可在 widget 调用之间传播错误。推荐的模式是将 UI 逻辑放在返回 `microui::Result<()>` 的函数中。

---

## 完整示例

### 最小示例（不依赖任何后端）

```rust
use microui::{Command, Context, Font, FontMetrics, Rect, Res};

struct SimpleMetrics;
impl FontMetrics for SimpleMetrics {
    fn text_width(&self, _font: Font, text: &str) -> i32 { text.len() as i32 * 8 }
    fn text_height(&self, _font: Font) -> i32 { 16 }
}

fn main() -> microui::Result<()> {
    let mut ctx = Context::new(Box::new(SimpleMetrics));

    // 模拟输入
    ctx.input_mousemove(100, 100);

    // UI 定义
    ctx.begin();

    if ctx.begin_window("Hello", Rect::new(40, 40, 300, 200))?
        .contains(Res::ACTIVE)
    {
        ctx.layout_row(1, &[-1], 24)?;
        ctx.label("Welcome to microui!")?;
        ctx.button("Click me")?;
    }
    ctx.end_window()?;

    ctx.end()?;

    // 遍历命令列表（这里只是打印，实际应渲染）
    let mut idx = 0;
    while let Some(cmd) = ctx.next_command(&mut idx) {
        println!("{:?}", cmd);
    }

    Ok(())
}
```

### Raylib 完整示例

```rust
use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::{Context, Rect, Res};
use raylib::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(800, 600)
        .title("microui + raylib")
        .build();

    let mut ctx = Context::new(Box::new(RaylibFontMetrics::new(20)));

    while !rl.window_should_close() {
        // 输入
        handle_input(&mut rl, &mut ctx);

        // UI
        ctx.begin();

        if ctx.begin_window("Demo", Rect::new(40, 40, 300, 450))?
            .contains(Res::ACTIVE)
        {
            ctx.layout_row(2, &[60, -1], 0)?;
            ctx.label("First:")?;
            if ctx.button("Button 1")?.contains(Res::SUBMIT) {
                println!("Pressed button 1");
            }

            ctx.label("Second:")?;
            if ctx.button("Button 2")?.contains(Res::SUBMIT) {
                ctx.open_popup("My popup")?;
            }

            if ctx.begin_popup("My popup")?.contains(Res::ACTIVE) {
                ctx.label("Hello world!")?;
                ctx.end_popup()?;
            }
        }
        ctx.end_window()?;
        ctx.end()?;

        // 渲染
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::DARKGRAY);
        let mut backend = RaylibBackend::new(&mut d, 20);
        backend.render(&ctx);
    }

    Ok(())
}
```

---

## 架构概览

```
┌────────────────────────────────────────────┐
│              你的应用程序                    │
│                                            │
│  输入事件 ──────► ctx.input_*()             │
│  UI 定义  ──────► ctx.button() / 等         │
│  渲染     ◄────── ctx.next_command()        │
└────────────────────────────────────────────┘
         │                        ▲
         ▼                        │
┌────────────────────────────────────────────┐
│             microui Context                 │
│                                            │
│  • 输入状态                                 │
│  • ID 栈 (FNV-1a 哈希)                     │
│  • 布局栈                                   │
│  • 容器池 (ContainerPool)                   │
│  • 树节点池 (TreeNodePool)                  │
│  • 命令列表 (Vec<Command>)                  │
└────────────────────────────────────────────┘
         │                        ▲
         ▼                        │
┌────────────────────────────────────────────┐
│          RenderingBackend (可选)             │
│                                            │
│  trait: draw_rect / draw_text / draw_icon  │
│         begin_clip / end_clip              │
│                                            │
│  实现: RaylibBackend (feature-gated)        │
└────────────────────────────────────────────┘
```
