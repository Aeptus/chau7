//! Painting the terminal grid: cell backgrounds, text runs, underline styles,
//! hyperlinks, search matches, dangerous-command tint, images, line
//! timestamps, the cursor and IME text (`RustTerminalView.swift`
//! `RustGridView.draw`, `Rendering/`, `Performance/MetalTerminalRenderer.swift`).
//!
//! Text is shaped one row at a time with `force_width` set to the cell width,
//! so every glyph sits on the grid (wide characters are followed by a spacer
//! cell in the snapshot and stay aligned). With ligatures on, a ligature
//! glyph starts in its first cell and spans the cells of its characters.
//!
//! `view.rs` builds a [`FrameInputs`] in `render`, [`prepaint`] turns it
//! into a [`PaintState`] once the bounds are known, and [`paint_grid`] draws.

#[path = "cpu_renderer.rs"]
mod cpu_renderer;
#[path = "row_cache.rs"]
mod row_cache;

pub(crate) use cpu_renderer::CpuBitmap;
pub use cpu_renderer::init as init_cpu_text_system;
use cpu_renderer::{FrameCache, GridCanvas};
pub(crate) use cpu_renderer::{glyph_cache_bytes, glyph_cache_entries, release_glyph_cache};
use parking_lot::Mutex;
use row_cache::{PreparedRow, RecordedText, RowCache, RowStyle};

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chau7_next_core::color_schemes::ColorScheme;
use chau7_next_core::feature_profiler::{self, Feature};
use chau7_next_core::line_timestamps::{self, LineTimestamps};
use chau7_terminal::{
    CELL_FLAG_BOLD, CELL_FLAG_DIM, CELL_FLAG_HIDDEN, CELL_FLAG_INVERSE, CELL_FLAG_ITALIC,
    CELL_FLAG_STRIKETHROUGH, CELL_FLAG_UNDERLINE, OwnedCell, UNDERLINE_CURL, UNDERLINE_DASHED,
    UNDERLINE_DOTTED, UNDERLINE_DOUBLE,
};
use gpui::{
    App, Bounds, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, Pixels,
    SharedString, StrikethroughStyle, TextRun, UnderlineStyle, Window, fill, font, outline, point,
    px, size,
};

use super::images::{ImageLayer, Placement};
use super::session::TerminalSession;
use crate::settings::{CursorShape, Settings, fallback_fonts};
use crate::theme::{rgb_tuple, scheme_color};

/// Font and cell geometry for one font size.
#[derive(Debug, Clone)]
pub struct CellMetrics {
    pub font: Font,
    pub font_size: Pixels,
    pub cell_width: Pixels,
    pub line_height: Pixels,
    /// Distance from the top of a row to the underline.
    pub underline_y: Pixels,
}

impl CellMetrics {
    pub fn measure(settings: &Settings, font_size: f32, window: &mut Window) -> Self {
        let f = terminal_font(settings, window);
        let font_size = px(font_size);
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(&f);
        let cell_width = text_system
            .advance(font_id, font_size, 'm')
            .map(|s| s.width)
            .unwrap_or(font_size * 0.6);
        let line_height = (font_size * settings.appearance.line_height).round();
        let ascent = text_system.ascent(font_id, font_size);
        let descent = text_system.descent(font_id, font_size).abs();
        let baseline = (line_height - ascent - descent) / 2.0 + ascent;
        let underline_y = (baseline + (descent * 0.4).max(px(1.0))).min(line_height - px(1.0));
        Self {
            font: f,
            font_size,
            cell_width,
            line_height,
            underline_y,
        }
    }
}

/// Resolve the configured family and ordered monospace fallbacks directly.
/// Catalogue enumeration must not sit on the terminal measurement/paint path.
pub fn terminal_font(settings: &Settings, window: &Window) -> Font {
    use chau7_next_core::work_profiler::{self, Key, Queue};
    let mut resolution = work_profiler::begin(Key::work(
        "font_resolution",
        "select",
        "application",
        "terminal_metrics",
        Queue::Main,
    ));
    resolution.items(1);
    let ligatures = settings.appearance.rendering.gpu_renderer
        && window
            .renderer_diagnostics()
            .is_none_or(|d| d.backend != "software");
    select_terminal_font(settings, ligatures, |font| {
        window.text_system().try_resolve_font(font).is_ok()
    })
}

fn select_terminal_font(
    settings: &Settings,
    ligatures_supported: bool,
    mut can_load: impl FnMut(&Font) -> bool,
) -> Font {
    let appearance = &settings.appearance;
    let mut f = font(SharedString::from(appearance.font_family.clone()));
    f.fallbacks = Some(FontFallbacks::from_fonts(fallback_fonts()));
    f.weight = ns_font_weight(appearance.font_weight);
    f.features = font_features(appearance.ligatures && ligatures_supported);
    for family in std::iter::once(appearance.font_family.clone()).chain(fallback_fonts()) {
        f.family = family.into();
        if can_load(&f) {
            return f;
        }
    }
    // Preserve the existing last-resort behavior when no candidate loads.
    f.family = appearance.font_family.clone().into();
    f
}

/// Ligatures on or off. Swift draws ligatures only in its Metal renderer, so
/// they follow the "Metal Renderer" setting too.
pub fn font_features(ligatures: bool) -> FontFeatures {
    let value = u32::from(ligatures);
    FontFeatures(Arc::new(vec![
        ("calt".into(), value),
        ("liga".into(), value),
    ]))
}

/// NSFontManager weight (0 ultralight, 5 regular, 9 bold, 14 heaviest) to a
/// CSS weight.
pub fn ns_font_weight(weight: i32) -> FontWeight {
    const TABLE: [f32; 15] = [
        100.0, 100.0, 200.0, 300.0, 350.0, 400.0, 500.0, 500.0, 600.0, 700.0, 800.0, 800.0, 900.0,
        900.0, 900.0,
    ];
    FontWeight(TABLE[weight.clamp(0, 14) as usize])
}

/// State kept by the view between frames for what is drawn over the grid.
pub struct Overlays {
    pub images: ImageLayer,
    pub timestamps: LineTimestamps,
    /// Last output (typing echoes count): the cursor stays solid for 1 s after it.
    pub last_activity: Instant,
    /// Last time the view was painted (a hidden tab is not).
    pub last_paint: Instant,
    last_history: u32,
    cpu_frame: Arc<Mutex<FrameCache>>,
    // Prepared GPUI primitives stay on the UI thread, alongside prepaint and paint.
    rows: Rc<RefCell<RowCache>>,
}

impl Default for Overlays {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            images: ImageLayer::default(),
            timestamps: LineTimestamps::default(),
            last_activity: now,
            last_paint: now,
            last_history: 0,
            cpu_frame: Arc::new(Mutex::new(FrameCache::default())),
            rows: Rc::default(),
        }
    }
}

impl Overlays {
    pub fn renderer_diagnostics(&self) -> serde_json::Value {
        let mut value = self.cpu_frame.lock().diagnostics();
        value["inline_images"] = self.images.allocation_snapshot();
        value["row_cache"] = self.rows.borrow().diagnostics();
        value
    }
    pub fn cache_bytes(&self) -> u64 {
        self.cpu_frame.lock().bytes() + self.rows.borrow().bytes()
    }
    pub fn reclaim_cache(&mut self, cx: &mut App) -> u64 {
        let mut work =
            chau7_next_core::work_profiler::begin(chau7_next_core::work_profiler::Key::work(
                "cpu_bitmap_cache_reclaim",
                "memory_pressure",
                "application",
                "terminal_overlays",
                chau7_next_core::work_profiler::Queue::Main,
            ));
        let (bytes, items) = self.cpu_frame.lock().reclaim_footprint();
        let mut rows = self.rows.borrow_mut();
        let bytes = bytes + rows.bytes();
        rows.clear();
        drop(rows);
        work.bytes(usize::try_from(bytes).unwrap_or(usize::MAX));
        work.items(items);
        self.release_cpu_frame(cx);
        bytes
    }
    pub fn release_cpu_frame(&mut self, cx: &mut App) {
        self.cpu_frame.lock().release(cx);
    }

    /// After each output batch: take decoded images, follow the scrollback,
    /// stamp new lines.
    pub fn on_output(&mut self, session: &TerminalSession, settings: &Settings) {
        let start = Instant::now();
        self.on_output_inner(session, settings);
        feature_profiler::record(
            Feature::OutputMainThread,
            start.elapsed().as_secs_f64() * 1000.0,
            0,
        );
    }

    fn on_output_inner(&mut self, session: &TerminalSession, settings: &Settings) {
        self.last_activity = Instant::now();
        let images = session.take_images();
        if !images.is_empty() {
            self.images.ingest(images, settings);
        }
        let grid = &session.grid;
        let history = grid.scrollback_rows;
        if history < self.last_history {
            self.timestamps.shift((self.last_history - history) as i64);
        }
        self.last_history = history;
        self.images.track_history(history);
        if settings.appearance.display.line_timestamps {
            let line = history as i64 - grid.display_offset as i64 + session.cursor.1 as i64;
            self.timestamps.record(line, chrono::Local::now());
        }
    }

    /// Clear Scrollback.
    pub fn clear(&mut self) {
        self.images.clear();
        self.timestamps.clear();
    }

    /// Cursor blink: solid for 1 s after output or typing.
    pub fn blink_hold(&self) -> bool {
        self.last_activity.elapsed() < Duration::from_secs(1)
    }

    /// Whether the view was painted recently (visible).
    pub fn recently_painted(&self, within: Duration) -> bool {
        self.last_paint.elapsed() < within
    }
}

/// Immutable between search updates and shared by screen and print frames.
pub type SearchMatches = Arc<[(i64, Range<usize>)]>;

/// What `render` knows before layout.
pub struct FrameInputs {
    pub gpu_renderer: bool,
    pub metrics: CellMetrics,
    pub focused: bool,
    pub show_cursor: bool,
    pub cursor_shape: CursorShape,
    pub cursor_color: Hsla,
    pub background: Hsla,
    pub link_color: Hsla,
    pub match_color: Hsla,
    pub active_match_color: Hsla,
    /// Search matches as (absolute line, columns) and the current one.
    pub matches: SearchMatches,
    pub active_match: Option<usize>,
    pub marked_text: Option<String>,
    /// Viewport rows tinted as dangerous (typed command lines and output
    /// rows from the throttled scan, see `view/danger.rs`).
    pub danger_rows: Vec<usize>,
    pub timestamps: bool,
    pub timestamp_format: String,
    /// Local echo predictions as (column, screen row, character).
    pub local_echo: Vec<(i32, i32, char)>,
}

impl FrameInputs {
    /// Colors and options from the settings.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        settings: &Settings,
        metrics: CellMetrics,
        focused: bool,
        cursor_on: bool,
        matches: SearchMatches,
        active_match: Option<usize>,
        marked_text: Option<String>,
    ) -> Self {
        let appearance = &settings.appearance;
        let scheme = appearance.color_scheme;
        let background = scheme_color(scheme.background);
        let dark = background.l < 0.5;
        Self {
            gpu_renderer: appearance.rendering.gpu_renderer,
            metrics,
            focused,
            show_cursor: cursor_on || !focused || !appearance.cursor_blink,
            cursor_shape: appearance.cursor_shape.clone(),
            cursor_color: cursor_color(scheme, &appearance.cursor_color),
            background: background.opacity(crate::theme::content_opacity_for(settings)),
            link_color: link_color(dark),
            // NSColor.systemYellow at 28 %, systemOrange at 45 %.
            match_color: if dark {
                rgb_tuple((255, 214, 10)).opacity(0.28)
            } else {
                rgb_tuple((255, 204, 0)).opacity(0.28)
            },
            active_match_color: if dark {
                rgb_tuple((255, 159, 10)).opacity(0.45)
            } else {
                rgb_tuple((255, 149, 0)).opacity(0.45)
            },
            matches,
            active_match,
            marked_text,
            danger_rows: Vec::new(),
            timestamps: appearance.display.line_timestamps,
            timestamp_format: appearance.display.timestamp_format.clone(),
            local_echo: Vec::new(),
        }
    }
}

/// `terminal.cursorColor` when it parses, else the scheme's cursor color.
pub fn cursor_color(scheme: &ColorScheme, custom: &str) -> Hsla {
    let custom = custom.trim();
    if !custom.is_empty()
        && let Some(rgb) = chau7_next_core::color_parsing::parse_hex(custom)
    {
        return gpui::Rgba {
            r: rgb.red as f32,
            g: rgb.green as f32,
            b: rgb.blue as f32,
            a: 1.0,
        }
        .into();
    }
    scheme_color(scheme.cursor)
}

/// `NSColor.linkColor` in dark and light appearance.
pub fn link_color(dark: bool) -> Hsla {
    if dark {
        rgb_tuple((65, 156, 255))
    } else {
        rgb_tuple((0, 104, 218))
    }
}

/// Everything the paint closure needs, computed in prepaint.
pub struct PaintState {
    visibility: &'static str,
    cpu_frame: Arc<Mutex<FrameCache>>,
    /// The view's prepared rows; a private one for offscreen snapshots.
    rows_cache: Rc<RefCell<RowCache>>,
    inputs: FrameInputs,
    cols: u16,
    rows: u16,
    cells: Vec<OwnedCell>,
    clusters: HashMap<usize, String>,
    cursor: Option<(u16, u16)>,
    exited: bool,
    /// Rows holding a dangerous command (`CommandRiskDetection`), tinted red.
    danger_rows: Vec<usize>,
    /// Search matches in this viewport: (row, columns, current).
    highlights: Vec<(usize, Range<usize>, bool)>,
    images: Vec<Placement>,
    /// (row, label) for line timestamps.
    stamps: Vec<(usize, SharedString)>,
}

/// At most this many matches are highlighted per screen (Swift's cap).
const MAX_VISIBLE_MATCHES: usize = 300;

/// Snapshot the session for painting. `overlays` places the images and
/// timestamps for this viewport.
pub fn prepaint(
    session: &TerminalSession,
    inputs: FrameInputs,
    overlays: &mut Overlays,
) -> PaintState {
    prepaint_inner(session, inputs, overlays, true)
}

/// Prepare owned paint state without changing the view's displayed-frame state.
pub(crate) fn snapshot_state(
    session: &TerminalSession,
    inputs: FrameInputs,
    overlays: &mut Overlays,
) -> PaintState {
    prepaint_inner(session, inputs, overlays, false)
}

fn prepaint_inner(
    session: &TerminalSession,
    mut inputs: FrameInputs,
    overlays: &mut Overlays,
    commit_view_state: bool,
) -> PaintState {
    let visibility = session.profiling_phase();
    let mut stage =
        chau7_next_core::work_profiler::begin(chau7_next_core::work_profiler::Key::work(
            "prepaint_snapshot",
            "layout",
            visibility,
            "terminal_painter",
            chau7_next_core::work_profiler::Queue::Main,
        ));
    stage.items(session.grid.cells.len());
    if commit_view_state {
        overlays.last_paint = Instant::now();
    }
    let grid = &session.grid;
    let offset = grid.display_offset as i32;
    let cursor_row = session.cursor.1 as i32 + offset;
    let cursor = (grid.cursor_visible
        && inputs.show_cursor
        && session.exited.is_none()
        && cursor_row >= 0
        && cursor_row < grid.rows as i32)
        .then_some((session.cursor.0, cursor_row as u16));
    let danger_rows = std::mem::take(&mut inputs.danger_rows);
    // Absolute line of viewport row 0.
    let top = grid.scrollback_rows as i64 - grid.display_offset as i64;
    let mut highlights = Vec::new();
    for (index, (line, range)) in inputs.matches.iter().enumerate() {
        let row = line - top;
        if (0..grid.rows as i64).contains(&row) {
            highlights.push((
                row as usize,
                range.clone(),
                Some(index) == inputs.active_match,
            ));
            if highlights.len() >= MAX_VISIBLE_MATCHES {
                break;
            }
        }
    }
    // Keep the current match even past the cap.
    if let Some((line, range)) = inputs.active_match.and_then(|i| inputs.matches.get(i))
        && !highlights.iter().any(|h| h.2)
        && (0..grid.rows as i64).contains(&(line - top))
    {
        highlights.push(((line - top) as usize, range.clone(), true));
    }
    let m = &inputs.metrics;
    let images = if overlays.images.is_empty() {
        if commit_view_state {
            overlays.images.last_placements.clear();
        }
        Vec::new()
    } else if commit_view_state {
        overlays.images.place(
            (f32::from(m.cell_width), f32::from(m.line_height)),
            (grid.cols, grid.rows),
            grid.scrollback_rows,
            grid.display_offset,
        )
    } else {
        overlays.images.placements(
            (f32::from(m.cell_width), f32::from(m.line_height)),
            (grid.cols, grid.rows),
            grid.scrollback_rows,
            grid.display_offset,
        )
    };
    let stamps = if inputs.timestamps && !overlays.timestamps.is_empty() {
        let now = chrono::Local::now();
        (0..grid.rows as usize)
            .filter_map(|row| {
                let date = overlays.timestamps.get(top + row as i64)?;
                let label = line_timestamps::relative(date, now, &inputs.timestamp_format);
                Some((row, SharedString::from(label)))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut clusters = grid.clusters.clone();
    for &(col, row, _) in &inputs.local_echo {
        let row = row + offset;
        if col >= 0 && col < grid.cols as i32 && row >= 0 {
            clusters.remove(&(row as usize * grid.cols as usize + col as usize));
        }
    }
    PaintState {
        visibility,
        cpu_frame: overlays.cpu_frame.clone(),
        rows_cache: if commit_view_state {
            overlays.rows.clone()
        } else {
            Rc::default()
        },
        clusters,
        cols: grid.cols,
        rows: grid.rows,
        cells: with_local_echo(grid.cells.clone(), grid.cols, offset, &inputs.local_echo),
        cursor,
        exited: session.exited.is_some(),
        danger_rows,
        highlights,
        images,
        stamps,
        inputs,
    }
}

/// The grid cells with local echo predictions drawn in (screen rows are
/// shifted by the scroll offset).
pub fn with_local_echo(
    mut cells: Vec<chau7_terminal::OwnedCell>,
    cols: u16,
    offset: i32,
    echo: &[(i32, i32, char)],
) -> Vec<chau7_terminal::OwnedCell> {
    for &(col, row, c) in echo {
        let row = row + offset;
        if col < 0 || row < 0 || col >= cols as i32 {
            continue;
        }
        if let Some(cell) = cells.get_mut(row as usize * cols as usize + col as usize) {
            cell.character = c;
        }
    }
    cells
}

/// A Unicode grapheme may span several native terminal cells. Keep the
/// original column range for positioning while shaping the sequence together.
#[derive(Debug, PartialEq, Eq)]
struct TextChunk {
    columns: Range<usize>,
    natural: bool,
}
fn text_chunks(
    cells: &[OwnedCell],
    clusters: &HashMap<usize, String>,
    start: usize,
) -> Vec<TextChunk> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut text = String::new();
    let mut spans = Vec::new();
    for (col, cell) in cells.iter().enumerate() {
        if cell.continuation {
            continue;
        }
        let offset = text.len();
        text.push_str(cell_text(cell, clusters.get(&(start + col))).as_ref());
        spans.push((col, offset, text.len()));
    }
    let mut chunks: Vec<TextChunk> = Vec::new();
    let mut span = 0;
    for (offset, grapheme) in text.grapheme_indices(true) {
        while span < spans.len() && spans[span].2 <= offset {
            span += 1;
        }
        if span == spans.len() {
            break;
        }
        let first = span;
        let end = offset + grapheme.len();
        while span + 1 < spans.len() && spans[span + 1].1 < end {
            span += 1;
        }
        let first_col = spans[first].0;
        let last_col = spans[span].0;
        if chunks.last().is_some_and(|previous| {
            previous.columns.start <= first_col && previous.columns.end > last_col
        }) {
            continue;
        }
        let natural = first != span
            || cells[first_col].width > 1
            || clusters.contains_key(&(start + first_col));
        if !natural
            && let Some(previous) = chunks.last_mut()
            && !previous.natural
            && previous.columns.end == first_col
        {
            previous.columns.end = last_col + 1;
        } else {
            chunks.push(TextChunk {
                columns: first_col..last_col + 1,
                natural,
            });
        }
    }
    chunks
}

/// Split a grid-aligned chunk at runs of blank cells. Blanks draw nothing
/// (backgrounds are painted separately), yet GPUI walks every shaped space
/// glyph of a line on every frame; a full-screen TUI row is mostly blank.
/// Leading and trailing blanks are dropped; shorter gaps stay inside a segment.
fn visible_segments(
    cells: &[OwnedCell],
    clusters: &HashMap<usize, String>,
    start: usize,
    columns: Range<usize>,
) -> Vec<Range<usize>> {
    const GAP: usize = 4;
    let blank = |col: usize| {
        let cell = &cells[col];
        !cell.continuation
            && matches!(cell.character, ' ' | '\0')
            && cell.underline == 0
            && cell.link_id == 0
            && cell.flags & (CELL_FLAG_UNDERLINE | CELL_FLAG_STRIKETHROUGH) == 0
            && !clusters.contains_key(&(start + col))
    };
    let mut segments = Vec::new();
    let mut open: Option<usize> = None;
    let mut blanks = 0;
    for col in columns.clone() {
        if blank(col) {
            blanks += 1;
            if blanks == GAP
                && let Some(first) = open.take()
            {
                segments.push(first..col + 1 - GAP);
            }
        } else {
            open.get_or_insert(col);
            blanks = 0;
        }
    }
    if let Some(first) = open {
        segments.push(first..columns.end - blanks);
    }
    segments
}

fn cell_text<'a>(cell: &OwnedCell, cluster: Option<&'a String>) -> Cow<'a, str> {
    if cell.flags & CELL_FLAG_HIDDEN != 0 {
        return Cow::Borrowed(" ");
    }
    if let Some(cluster) = cluster {
        return Cow::Borrowed(cluster.as_str());
    }
    match cell.character {
        '\0' => Cow::Borrowed(" "),
        character => Cow::Owned(character.to_string()),
    }
}

fn cell_colors(cell: &OwnedCell) -> ((u8, u8, u8), (u8, u8, u8)) {
    if cell.flags & CELL_FLAG_INVERSE != 0 {
        (cell.bg, cell.fg)
    } else {
        (cell.fg, cell.bg)
    }
}

/// Underline drawn by hand (GPUI draws only straight and wavy lines).
struct Decoration {
    col: usize,
    len: usize,
    style: u8,
    color: Hsla,
}

/// How a cell is underlined: the run style GPUI draws, or a hand-drawn variant.
fn underline_for(cell: &OwnedCell, color: Hsla, link_color: Hsla) -> (Option<UnderlineStyle>, u8) {
    if cell.flags & CELL_FLAG_UNDERLINE != 0 {
        return match cell.underline {
            UNDERLINE_CURL => (
                Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(color),
                    wavy: true,
                }),
                0,
            ),
            UNDERLINE_DOUBLE | UNDERLINE_DOTTED | UNDERLINE_DASHED => (None, cell.underline),
            _ => (
                Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(color),
                    wavy: false,
                }),
                0,
            ),
        };
    }
    // OSC 8 hyperlinks: underlined in the link color.
    if cell.link_id != 0 {
        return (
            Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(link_color),
                wavy: false,
            }),
            0,
        );
    }
    (None, 0)
}

pub fn paint_grid(
    bounds: Bounds<Pixels>,
    state: PaintState,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if crate::hang_watchdog::render_blocked() {
        return false;
    }
    let mut stage =
        chau7_next_core::work_profiler::begin(chau7_next_core::work_profiler::Key::work(
            "grid_paint",
            "draw",
            state.visibility,
            "terminal_painter",
            chau7_next_core::work_profiler::Queue::Main,
        ));
    stage.items(state.cells.len());
    feature_profiler::measure(Feature::TerminalRender, 0, || {
        paint_grid_inner(bounds, state, window, cx)
    });
    true
}

fn paint_grid_inner(bounds: Bounds<Pixels>, state: PaintState, window: &mut Window, cx: &mut App) {
    let mut canvas = GridCanvas::new(
        window,
        bounds,
        state.inputs.gpu_renderer,
        state.cpu_frame.clone(),
        state.visibility,
        cx,
    );
    paint_grid_content(bounds, state, &mut canvas, cx);
    canvas.finish(cx);
}

/// Render a view-sized snapshot through the same grid painter, forcing the
/// existing software canvas and leaving the displayed-frame cache untouched.
pub(crate) fn render_snapshot(
    state: PaintState,
    size: gpui::Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> anyhow::Result<CpuBitmap> {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size);
    let mut canvas = GridCanvas::new_offscreen(window, bounds, state.visibility, cx)?;
    paint_grid_content(bounds, state, &mut canvas, cx);
    canvas.finish_offscreen()
}

fn paint_grid_content(
    bounds: Bounds<Pixels>,
    state: PaintState,
    canvas: &mut GridCanvas<'_>,
    cx: &mut App,
) {
    let window = canvas;
    let inputs = &state.inputs;
    let m = &inputs.metrics;
    let cols = state.cols as usize;
    window.paint_quad(fill(bounds, inputs.background));
    let default_bg = {
        let c = inputs.background.to_rgb();
        (
            (c.r * 255.0).round() as u8,
            (c.g * 255.0).round() as u8,
            (c.b * 255.0).round() as u8,
        )
    };
    let cell_rect = |col: usize, row: usize, len: usize| {
        Bounds::new(
            point(
                bounds.left() + m.cell_width * col as f32,
                bounds.top() + m.line_height * row as f32,
            ),
            size(m.cell_width * len as f32, m.line_height),
        )
    };

    let style = RowStyle {
        font: m.font.clone(),
        font_size: m.font_size,
        cell_width: m.cell_width,
        link_color: inputs.link_color,
        default_bg,
    };
    let mut rows_cache = state.rows_cache.borrow_mut();
    rows_cache.begin_frame(&style, state.rows as usize);
    let clusters_by_row = row_cache::clusters_by_row(&state.clusters, cols, state.rows as usize);
    // Fixed for the whole row pass: nothing below pushes a mask or opacity.
    let paint_context = window.paint_context();
    let pass_started = Instant::now();
    let mut prepared = 0;
    let mut preparation = Duration::ZERO;
    for (row, row_clusters) in clusters_by_row.iter().enumerate() {
        let y = bounds.top() + m.line_height * row as f32;
        let start = row * cols;
        let Some(row_cells) = state.cells.get(start..start + cols) else {
            break;
        };
        if !rows_cache.reuse(row, row_cells, row_clusters) {
            let began = Instant::now();
            let row_paint = prepare_row(row_cells, row_clusters, &state, start, default_bg, window);
            rows_cache.store(row, row_paint);
            preparation += began.elapsed();
            prepared += 1;
        }
        let Some(row_paint) = rows_cache.get_mut(row) else {
            continue;
        };

        for &(col, len, bg) in &row_paint.backgrounds {
            window.paint_quad(fill(cell_rect(col, row, len), rgb_tuple(bg)));
        }
        if state.danger_rows.contains(&row) {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left(), y),
                    size(bounds.size.width, m.line_height),
                ),
                gpui::hsla(0.0, 0.85, 0.5, 0.14),
            ));
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left() - px(3.0), y),
                    size(px(2.0), m.line_height),
                ),
                gpui::hsla(0.0, 0.85, 0.55, 0.9),
            ));
        }

        // Search matches, inset by half a point like `TerminalHighlightView`.
        for (hl_row, range, active) in &state.highlights {
            if *hl_row != row || range.start >= cols {
                continue;
            }
            let len = (range.end.min(cols) - range.start).max(1);
            let rect = cell_rect(range.start, row, len);
            let rect = Bounds::new(
                point(rect.left() + px(0.5), rect.top() + px(0.5)),
                size(rect.size.width - px(1.0), rect.size.height - px(1.0)),
            );
            let color = if *active {
                inputs.active_match_color
            } else {
                inputs.match_color
            };
            window.paint_quad(fill(rect, color));
        }

        let origin = point(bounds.left(), y);
        let recorded = paint_context.as_ref().and_then(|context| {
            row_paint
                .text
                .as_ref()
                .and_then(|text| text.valid_for(origin, m.line_height, context))
        });
        if let Some(primitives) = recorded {
            window.replay_text(primitives);
        } else {
            let mark = window.paint_mark();
            let mut complete = true;
            for (col, line, runs) in &row_paint.lines {
                complete &= window
                    .paint_line(
                        line,
                        point(bounds.left() + m.cell_width * *col as f32, y),
                        m.line_height,
                        runs,
                        cx,
                    )
                    .is_ok();
            }
            // A failed line left a partial row; never replay that.
            // The software surface records nothing and keeps what is there.
            if let Some((context, mark)) = paint_context.clone().zip(mark) {
                row_paint.text = window
                    .record_since(mark)
                    .filter(|_| complete)
                    .map(|primitives| {
                        RecordedText::new(origin, m.line_height, context, primitives)
                    });
            }
        }
        for d in &row_paint.decorations {
            paint_decoration(d, bounds.left(), y, m, window);
        }
    }
    drop(rows_cache);
    // One sample per frame: how many rows changed and what preparing them
    // cost, against the whole row pass (reuse plus primitive submission).
    chau7_next_core::work_profiler::record(
        chau7_next_core::work_profiler::Key::work(
            "row_prepare",
            "draw",
            state.visibility,
            "terminal_painter",
            chau7_next_core::work_profiler::Queue::Main,
        ),
        preparation.as_secs_f64() * 1000.0,
        0,
        prepared,
        prepared == 0,
    );
    chau7_next_core::work_profiler::record(
        chau7_next_core::work_profiler::Key::work(
            "row_pass",
            "draw",
            state.visibility,
            "terminal_painter",
            chau7_next_core::work_profiler::Queue::Main,
        ),
        pass_started.elapsed().as_secs_f64() * 1000.0,
        0,
        state.rows as usize,
        false,
    );

    // Images over the text, clipped to the grid.
    for placement in &state.images {
        let image_bounds = Bounds::new(
            bounds.origin + placement.bounds.origin,
            placement.bounds.size,
        );
        let _ = window.paint_image(
            bounds,
            image_bounds,
            gpui::Corners::default(),
            placement.render.clone(),
            0,
            false,
        );
    }

    // Line timestamps in the right margin (`TimestampOverlayView`: 9 pt, secondary).
    if !state.stamps.is_empty() {
        let fg = scheme_fg_muted(inputs.background);
        let font_size = px(9.0);
        for (row, label) in &state.stamps {
            let run = TextRun {
                len: label.len(),
                font: m.font.clone(),
                color: fg,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                label.clone(),
                font_size,
                std::slice::from_ref(&run),
                None,
            );
            let x = bounds.right() - line.width - px(2.0);
            let _ = window.paint_line(
                &line,
                point(x, bounds.top() + m.line_height * *row as f32),
                m.line_height,
                std::slice::from_ref(&run),
                cx,
            );
        }
    }

    paint_cursor(bounds, &state, window, cx);

    if state.exited {
        let label: SharedString =
            crate::l10n::platform("[Process exited. Press Cmd+W to close the tab.]").into();
        let run = TextRun {
            len: label.len(),
            font: m.font.clone(),
            color: gpui::hsla(0.0, 0.0, 0.6, 1.0),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line =
            window
                .text_system()
                .shape_line(label, m.font_size, std::slice::from_ref(&run), None);
        let _ = window.paint_line(
            &line,
            point(
                bounds.left() + px(4.0),
                bounds.bottom() - m.line_height - px(4.0),
            ),
            m.line_height,
            std::slice::from_ref(&run),
            cx,
        );
    }
}

/// Background runs, shaped text and hand-drawn underlines of one row: the
/// per-row work [`RowCache`] skips while the row is unchanged.
fn prepare_row(
    row_cells: &[OwnedCell],
    row_clusters: &[(usize, &String)],
    state: &PaintState,
    start: usize,
    default_bg: (u8, u8, u8),
    window: &mut GridCanvas<'_>,
) -> PreparedRow {
    let inputs = &state.inputs;
    let m = &inputs.metrics;
    let cols = row_cells.len();
    let mut row_paint = PreparedRow::new(row_cells, row_clusters);

    // Backgrounds: merge runs of the same non-default color.
    let mut col = 0;
    while col < cols {
        let (_, bg) = cell_colors(&row_cells[col]);
        let mut end = col + 1;
        while end < cols && cell_colors(&row_cells[end]).1 == bg {
            end += 1;
        }
        if bg != default_bg {
            row_paint.backgrounds.push((col, end - col, bg));
        }
        col = end;
    }

    let mut decorations: Vec<Decoration> = Vec::new();
    let segments = text_chunks(row_cells, &state.clusters, start)
        .into_iter()
        .flat_map(|chunk| {
            if chunk.natural {
                vec![chunk]
            } else {
                visible_segments(row_cells, &state.clusters, start, chunk.columns)
                    .into_iter()
                    .map(|columns| TextChunk {
                        columns,
                        natural: false,
                    })
                    .collect()
            }
        });
    for chunk in segments {
        let mut text = String::with_capacity(chunk.columns.len());
        let mut runs: Vec<TextRun> = Vec::new();
        let mut any_visible = false;
        for col in chunk.columns.clone() {
            let cell = &row_cells[col];
            if cell.continuation {
                continue;
            }
            let contents = cell_text(cell, state.clusters.get(&(start + col)));
            // One extended grapheme uses its leading cell style. Style
            // boundaries inside a ZWJ sequence must not split its shaping.
            let cell = if chunk.natural {
                &row_cells[chunk.columns.start]
            } else {
                cell
            };
            let (fg, bg) = cell_colors(cell);
            let mut color = rgb_tuple(if cell.flags & CELL_FLAG_HIDDEN != 0 {
                bg
            } else {
                fg
            });
            if cell.flags & CELL_FLAG_DIM != 0 {
                color.a *= 0.6;
            }
            let mut run_font = m.font.clone();
            if chunk.natural {
                run_font.features = FontFeatures::default();
            }
            if cell.flags & CELL_FLAG_BOLD != 0 {
                run_font.weight = FontWeight(run_font.weight.0.max(FontWeight::BOLD.0));
            }
            if cell.flags & CELL_FLAG_ITALIC != 0 {
                run_font.style = FontStyle::Italic;
            }
            let (underline, hand_drawn) = underline_for(cell, color, inputs.link_color);
            if hand_drawn != 0 {
                match decorations.last_mut() {
                    Some(d)
                        if d.style == hand_drawn && d.color == color && d.col + d.len == col =>
                    {
                        d.len += usize::from(cell.width.max(1))
                    }
                    _ => decorations.push(Decoration {
                        col,
                        len: usize::from(cell.width.max(1)),
                        style: hand_drawn,
                        color,
                    }),
                }
            }
            let strikethrough =
                (cell.flags & CELL_FLAG_STRIKETHROUGH != 0).then(|| StrikethroughStyle {
                    thickness: px(1.0),
                    color: Some(color),
                });
            let len = contents.len();
            any_visible |=
                contents.as_ref() != " " || underline.is_some() || strikethrough.is_some();
            text.push_str(contents.as_ref());
            match runs.last_mut() {
                Some(last)
                    if last.color == color
                        && last.font == run_font
                        && last.underline == underline
                        && last.strikethrough == strikethrough =>
                {
                    last.len += len;
                }
                _ => runs.push(TextRun {
                    len,
                    font: run_font,
                    color,
                    background_color: None,
                    underline,
                    strikethrough,
                }),
            }
        }
        if any_visible {
            let shape =
                chau7_next_core::work_profiler::begin(chau7_next_core::work_profiler::Key::work(
                    "shape_line",
                    "draw",
                    state.visibility,
                    "terminal_painter",
                    chau7_next_core::work_profiler::Queue::Main,
                ));
            let line = window.text_system().shape_line(
                text.into(),
                m.font_size,
                &runs,
                // Full clusters are shaped naturally, independently of the
                // next chunk's position. Normal runs keep the fast grid layout.
                (!chunk.natural).then_some(m.cell_width),
            );
            drop(shape);
            row_paint.lines.push((chunk.columns.start, line, runs));
        }
    }
    row_paint.decorations = decorations;
    row_paint
}

fn scheme_fg_muted(background: Hsla) -> Hsla {
    if background.l < 0.5 {
        gpui::hsla(0.0, 0.0, 0.85, 0.55)
    } else {
        gpui::hsla(0.0, 0.0, 0.15, 0.55)
    }
}

/// Double, dotted and dashed underlines (`RustGridView.draw` decorations).
fn paint_decoration(
    d: &Decoration,
    left: Pixels,
    y: Pixels,
    m: &CellMetrics,
    window: &mut GridCanvas<'_>,
) {
    let x0 = left + m.cell_width * d.col as f32;
    let width = m.cell_width * d.len as f32;
    let uy = y + m.underline_y;
    let thickness = px(1.0);
    let line = |x: Pixels, y: Pixels, w: Pixels| Bounds::new(point(x, y), size(w, thickness));
    match d.style {
        UNDERLINE_DOUBLE => {
            // Second line two thicknesses above (Swift draws it below the baseline line).
            window.paint_quad(fill(line(x0, uy, width), d.color));
            window.paint_quad(fill(line(x0, uy - thickness * 2.0, width), d.color));
        }
        UNDERLINE_DOTTED => {
            let step = 3.0;
            let mut x = 0.0;
            while x < f32::from(width) {
                let w = (f32::from(width) - x).min(1.5);
                window.paint_quad(fill(line(x0 + px(x), uy, px(w)), d.color));
                x += step;
            }
        }
        UNDERLINE_DASHED => {
            // Per cell: dash 30 % of the cell, gap 15 %.
            let cw = f32::from(m.cell_width);
            let (dash, gap) = (cw * 0.3, cw * 0.15);
            let mut x = 0.0;
            while x < f32::from(width) {
                let w = (f32::from(width) - x).min(dash);
                window.paint_quad(fill(line(x0 + px(x), uy, px(w)), d.color));
                x += dash + gap;
            }
        }
        _ => {}
    }
}

fn paint_cursor(
    bounds: Bounds<Pixels>,
    state: &PaintState,
    window: &mut GridCanvas<'_>,
    cx: &mut App,
) {
    let inputs = &state.inputs;
    let m = &inputs.metrics;
    let cols = state.cols as usize;
    let Some((col, row)) = state.cursor else {
        return;
    };
    let origin = point(
        bounds.left() + m.cell_width * col as f32,
        bounds.top() + m.line_height * row as f32,
    );
    let index = row as usize * cols + col as usize;
    let width = state.cells.get(index).map_or(1, |cell| cell.width.max(1));
    let cell_bounds = Bounds::new(origin, size(m.cell_width * f32::from(width), m.line_height));
    if !inputs.focused {
        window.paint_quad(outline(
            cell_bounds,
            inputs.cursor_color,
            gpui::BorderStyle::Solid,
        ));
    } else {
        match inputs.cursor_shape {
            CursorShape::Block => {
                window.paint_quad(fill(cell_bounds, inputs.cursor_color));
                let index = row as usize * cols + col as usize;
                if let Some(cell) = state.cells.get(index)
                    && cell.character != ' '
                    && cell.character != '\0'
                {
                    let mut f = m.font.clone();
                    if cell.flags & CELL_FLAG_BOLD != 0 {
                        f.weight = FontWeight(f.weight.0.max(FontWeight::BOLD.0));
                    }
                    let s: SharedString = cell_text(cell, state.clusters.get(&index)).into();
                    let run = TextRun {
                        len: s.len(),
                        font: f,
                        color: inputs.background.opacity(1.0),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line = window.text_system().shape_line(
                        s,
                        m.font_size,
                        std::slice::from_ref(&run),
                        None,
                    );
                    let _ = window.paint_line(
                        &line,
                        origin,
                        m.line_height,
                        std::slice::from_ref(&run),
                        cx,
                    );
                }
            }
            CursorShape::Bar => {
                window.paint_quad(fill(
                    Bounds::new(origin, size(px(2.0), m.line_height)),
                    inputs.cursor_color,
                ));
            }
            CursorShape::Underline => {
                window.paint_quad(fill(
                    Bounds::new(
                        point(origin.x, origin.y + m.line_height - px(2.0)),
                        size(m.cell_width * f32::from(width), px(2.0)),
                    ),
                    inputs.cursor_color,
                ));
            }
        }
    }
    // IME composition text, underlined at the cursor.
    if let Some(marked) = inputs.marked_text.clone() {
        let s: SharedString = marked.into();
        let width = m.cell_width * s.chars().count() as f32;
        window.paint_quad(fill(
            Bounds::new(origin, size(width, m.line_height)),
            inputs.background,
        ));
        let run = TextRun {
            len: s.len(),
            font: m.font.clone(),
            color: inputs.cursor_color,
            background_color: None,
            underline: Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(inputs.cursor_color),
                wavy: false,
            }),
            strikethrough: None,
        };
        let line = window.text_system().shape_line(
            s,
            m.font_size,
            std::slice::from_ref(&run),
            Some(m.cell_width),
        );
        let _ = window.paint_line(&line, origin, m.line_height, std::slice::from_ref(&run), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_cells_borrow_a_space_and_ignore_grapheme_clusters() {
        let cell = OwnedCell {
            character: 'x',
            flags: CELL_FLAG_HIDDEN,
            ..Default::default()
        };
        let cluster = String::from("👩🏽‍💻");
        match cell_text(&cell, Some(&cluster)) {
            Cow::Borrowed(text) => assert_eq!(text.as_bytes(), b" "),
            Cow::Owned(text) => panic!("hidden cell allocated text: {text:?}"),
        }
    }

    #[test]
    fn nul_cells_borrow_a_space() {
        let cell = OwnedCell {
            character: '\0',
            ..Default::default()
        };
        match cell_text(&cell, None) {
            Cow::Borrowed(text) => assert_eq!(text.as_bytes(), b" "),
            Cow::Owned(text) => panic!("NUL cell allocated text: {text:?}"),
        }
    }

    #[test]
    fn grapheme_clusters_borrow_the_exact_multi_unicode_text() {
        let cell = OwnedCell {
            character: '👩',
            ..Default::default()
        };
        let cluster = String::from("👩🏽‍💻e\u{301}");
        match cell_text(&cell, Some(&cluster)) {
            Cow::Borrowed(text) => {
                assert!(std::ptr::eq(text, cluster.as_str()));
                assert_eq!(text.as_bytes(), cluster.as_bytes());
                assert_eq!(text, "👩🏽‍💻e\u{301}");
            }
            Cow::Owned(text) => panic!("grapheme cluster was copied: {text:?}"),
        }
    }

    #[test]
    fn ordinary_ascii_and_unicode_characters_are_owned_with_unchanged_utf8() {
        let ascii = OwnedCell {
            character: 'A',
            ..Default::default()
        };
        match cell_text(&ascii, None) {
            Cow::Owned(text) => assert_eq!(text.as_bytes(), b"A"),
            Cow::Borrowed(text) => panic!("ASCII character was borrowed: {text:?}"),
        }

        let unicode = OwnedCell {
            character: 'é',
            ..Default::default()
        };
        match cell_text(&unicode, None) {
            Cow::Owned(text) => assert_eq!(text.as_bytes(), "é".as_bytes()),
            Cow::Borrowed(text) => panic!("Unicode character was borrowed: {text:?}"),
        }
    }

    #[test]
    fn concealed_color_emoji_never_reaches_either_renderer() {
        let cell = OwnedCell {
            character: '👩',
            flags: CELL_FLAG_HIDDEN,
            ..Default::default()
        };
        assert_eq!(cell_text(&cell, Some(&"👩‍💻".to_string())), " ");
    }
    #[test]
    fn full_graphemes_are_anchored_to_grid_columns() {
        let mut cells = vec![OwnedCell::default(); 7];
        cells[0].character = 'a';
        cells[1].character = 'e';
        cells[2].character = '👩';
        cells[2].width = 2;
        cells[3].continuation = true;
        cells[3].width = 0;
        cells[4].character = '中';
        cells[4].width = 2;
        cells[5].continuation = true;
        cells[5].width = 0;
        cells[6].character = 'z';
        let clusters = HashMap::from([(8, "e\u{301}".to_string()), (9, "👩‍💻".to_string())]);
        assert_eq!(
            text_chunks(&cells, &clusters, 7)
                .into_iter()
                .map(|chunk| chunk.columns)
                .collect::<Vec<_>>(),
            vec![0..1, 1..2, 2..3, 4..5, 6..7]
        );
        assert_eq!(cell_text(&cells[1], clusters.get(&8)), "e\u{301}");
        assert_eq!(cell_text(&cells[2], clusters.get(&9)), "👩‍💻");
    }

    #[test]
    fn painter_consumes_the_terminal_snapshot_clusters() {
        let term = chau7_terminal::Chau7Terminal::new_headless(30, 1).unwrap();
        term.inject_output("❤\u{fe0f}👩‍💻🇫🇷a\u{20dd}z".as_bytes());
        let grid = term.grid_copy();
        let mut painted = String::new();
        for chunk in text_chunks(&grid.cells, &grid.clusters, 0) {
            for index in chunk.columns {
                if grid.cells[index].continuation {
                    continue;
                }
                painted.push_str(&cell_text(&grid.cells[index], grid.clusters.get(&index)));
            }
        }
        assert!(painted.starts_with("❤\u{fe0f}👩‍💻🇫🇷a\u{20dd}z"), "{painted}");
    }

    #[test]
    fn native_grid_emoji_sequences_are_each_one_naturally_shaped_chunk() {
        let term = chau7_terminal::Chau7Terminal::new_headless(80, 1).unwrap();
        term.inject_output("A👩🏽‍💻B👨‍👩‍👧‍👦C🇫🇷Da\u{20dd}E".as_bytes());
        let grid = term.grid_copy();
        let chunks = text_chunks(&grid.cells, &grid.clusters, 0);
        let rendered: Vec<(String, Range<usize>, bool)> = chunks
            .iter()
            .map(|chunk| {
                let text = chunk
                    .columns
                    .clone()
                    .filter(|index| !grid.cells[*index].continuation)
                    .map(|index| cell_text(&grid.cells[index], grid.clusters.get(&index)))
                    .collect::<String>();
                (text, chunk.columns.clone(), chunk.natural)
            })
            .collect();
        for sequence in ["👩🏽‍💻", "👨‍👩‍👧‍👦", "🇫🇷", "a\u{20dd}"] {
            let matching: Vec<_> = rendered
                .iter()
                .filter(|(text, _, _)| text == sequence)
                .collect();
            assert_eq!(matching.len(), 1, "{sequence}: {rendered:?}");
            assert!(matching[0].2);
        }
        let woman = rendered.iter().find(|(text, _, _)| text == "👩🏽‍💻").unwrap();
        assert_eq!(woman.1, 1..6);
        let family = rendered.iter().find(|(text, _, _)| text == "👨‍👩‍👧‍👦").unwrap();
        assert_eq!(family.1, 8..15);
        assert!(
            rendered
                .iter()
                .any(|(text, range, natural)| text == "B" && range.start == 7 && !*natural)
        );
    }

    #[test]
    fn control_boundaries_inside_one_native_cell_do_not_duplicate_its_paint() {
        let cells = vec![OwnedCell::default()];
        let clusters = HashMap::from([(0, "a\u{200b}".to_string())]);
        let chunks = text_chunks(&cells, &clusters, 0);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].columns, 0..1);
        assert!(chunks[0].natural);
    }
    #[test]
    fn blank_runs_split_lines_and_edges_are_trimmed() {
        let row: Vec<OwnedCell> = "  ab  c    d         "
            .chars()
            .map(|character| OwnedCell {
                character,
                ..OwnedCell::default()
            })
            .collect();
        let none = HashMap::new();
        // Gaps shorter than four cells stay inside a segment.
        assert_eq!(
            visible_segments(&row, &none, 0, 0..row.len()),
            vec![2..7, 11..12]
        );
        // An underlined or clustered blank is content, not a gap.
        let mut underlined = row.clone();
        underlined[8].flags |= CELL_FLAG_UNDERLINE;
        assert_eq!(
            visible_segments(&underlined, &none, 0, 0..row.len()),
            vec![2..12]
        );
        let clustered = HashMap::from([(20 + 9, "\u{00a0}".to_string())]);
        assert_eq!(
            visible_segments(&row, &clustered, 20, 0..row.len()),
            vec![2..12]
        );
        assert!(visible_segments(&row, &none, 0, 13..row.len()).is_empty());
    }

    #[test]
    fn ascii_rows_still_shape_in_one_batch() {
        let cells = vec![OwnedCell::default(); 80];
        assert_eq!(
            text_chunks(&cells, &HashMap::new(), 0)
                .into_iter()
                .map(|chunk| chunk.columns)
                .collect::<Vec<_>>(),
            vec![0..80]
        );
    }

    #[test]
    fn terminal_font_tries_loadable_monospace_candidates_with_final_style() {
        let mut settings = Settings::default();
        settings.appearance.font_family = "Missing test font".into();
        settings.appearance.font_weight = 9;
        settings.appearance.ligatures = true;
        let fallbacks = fallback_fonts();
        let wanted = &fallbacks[1];
        let mut tried = Vec::new();
        let selected = select_terminal_font(&settings, false, |candidate| {
            assert_eq!(candidate.weight, FontWeight::BOLD);
            assert_eq!(candidate.features.is_calt_enabled(), Some(false));
            assert!(candidate.fallbacks.is_some());
            tried.push(candidate.family.to_string());
            candidate.family.as_ref() == wanted.as_str()
        });
        assert_eq!(selected.family.as_ref(), wanted.as_str());
        assert_eq!(
            tried,
            vec![
                "Missing test font".to_string(),
                fallbacks[0].clone(),
                wanted.clone()
            ]
        );
    }

    #[test]
    fn terminal_font_keeps_configured_family_when_all_candidates_fail() {
        let mut settings = Settings::default();
        settings.appearance.font_family = "Unavailable test font".into();
        let selected = select_terminal_font(&settings, true, |_| false);
        assert_eq!(selected.family.as_ref(), settings.appearance.font_family);
        let mut calls = 0;
        let selected = select_terminal_font(&settings, true, |_| {
            calls += 1;
            true
        });
        assert_eq!(selected.family.as_ref(), settings.appearance.font_family);
        assert_eq!(calls, 1);
    }

    #[test]
    fn font_weights_follow_ns_font_manager() {
        assert_eq!(ns_font_weight(5), FontWeight::NORMAL);
        assert_eq!(ns_font_weight(9), FontWeight::BOLD);
        assert_eq!(ns_font_weight(-1), FontWeight(100.0));
        assert_eq!(ns_font_weight(99), FontWeight(900.0));
    }

    #[test]
    fn ligature_features() {
        assert_eq!(font_features(false).is_calt_enabled(), Some(false));
        assert_eq!(font_features(true).is_calt_enabled(), Some(true));
    }

    #[test]
    fn cursor_color_override() {
        let scheme = ColorScheme::named("Default");
        assert_eq!(cursor_color(scheme, ""), scheme_color(scheme.cursor));
        assert_eq!(
            cursor_color(scheme, "nonsense"),
            scheme_color(scheme.cursor)
        );
        let red = cursor_color(scheme, "#FF0000");
        assert_eq!(red.to_rgb().r, 1.0);
        assert_eq!(red.to_rgb().g, 0.0);
    }

    #[test]
    fn underline_variants() {
        let color = gpui::red();
        let link = gpui::blue();
        let mut cell = OwnedCell {
            flags: CELL_FLAG_UNDERLINE,
            underline: UNDERLINE_CURL,
            ..Default::default()
        };
        assert!(underline_for(&cell, color, link).0.unwrap().wavy);
        cell.underline = UNDERLINE_DOUBLE;
        assert_eq!(underline_for(&cell, color, link), (None, UNDERLINE_DOUBLE));
        cell.underline = 1;
        assert!(!underline_for(&cell, color, link).0.unwrap().wavy);
        // Hyperlink without SGR underline: link color.
        let link_cell = OwnedCell {
            link_id: 3,
            ..Default::default()
        };
        assert_eq!(
            underline_for(&link_cell, color, link).0.unwrap().color,
            Some(link)
        );
        assert_eq!(underline_for(&OwnedCell::default(), color, link), (None, 0));
    }
}
