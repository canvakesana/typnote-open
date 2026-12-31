//! typst-sync-helper
//!
//! 单次 Typst 编译同时产出 PDF 与「源码行 <-> PDF 页面坐标」同步映射（map v2）。
//! 不修改原文、不插入 metadata、不做第二次 typst query。
//!
//! 用法：
//!   typst-sync-helper compile --root R --main M --pdf P --map U
//!                              [--font-path F]... [--default-font F] [--default-size N]
//!   typst-sync-helper version

use base64::Engine as _;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::{Library, LibraryExt};
use typst::layout::{Abs, Frame, FrameItem};
use typst_layout::PagedDocument;
use typst::syntax::{FileId, LinkedNode, RootedPath, Source, VirtualPath, VirtualRoot};
use typst_ide::{autocomplete, Completion, CompletionKind, IdeWorld};
use typst::text::{Font, FontBook};
use typst::utils::{hash128, LazyHash};
use typst::{World, WorldExt};

const MAP_HEADER: &str = "#typstnote-map v2";

macro_rules! emitln {
    ($buf:expr, $($arg:tt)*) => {{
        $buf.push_str(&format!($($arg)*));
        $buf.push('\n');
    }};
}

/// 是否“非常规字符”：C0 控制符（除 \t \n \r）、DEL、C1、NBSP/软连字符、零宽/双向/行段分隔/词连接、
/// 非文件首 BOM、私用区。口径与文本实验页 SpikeTextActivity.isUnusual 一致，另含 C0/DEL 控制符。
fn is_unusual_typ_char(c: char) -> bool {
    let cp = c as u32;
    if cp < 0x20 {
        return c != '\t' && c != '\n' && c != '\r';
    }
    if cp == 0x7F {
        return true;
    }
    if (0x80..=0x9F).contains(&cp) {
        return true;
    }
    if cp == 0xA0 || cp == 0xAD {
        return true;
    }
    if (0x200B..=0x200F).contains(&cp) {
        return true;
    }
    if cp == 0x2028 || cp == 0x2029 {
        return true;
    }
    if (0x202A..=0x202E).contains(&cp) {
        return true;
    }
    if (0x2060..=0x2064).contains(&cp) {
        return true;
    }
    if (0x2066..=0x206F).contains(&cp) {
        return true;
    }
    if cp == 0xFEFF {
        return true;
    }
    if (0xE000..=0xF8FF).contains(&cp) {
        return true;
    }
    if (0xF0000..=0xFFFFD).contains(&cp) {
        return true;
    }
    if (0x100000..=0x10FFFD).contains(&cp) {
        return true;
    }
    false
}

/// 编译期转义：把非常规字符写成 Typst 的 `\u{xxxx}`（码点本身不变），只作用于编译视图、不改磁盘源文件。
/// 文件首 BOM 直接去掉；反引号 raw 段内保持原样（`\u{}` 在 raw 中会变成字面文本）。
/// `\u{}` 在 markup / math / 字符串里均合法，故仅跳过 raw 段。
fn escape_unusual_typ(source: &str) -> String {
    let src = source.strip_prefix('\u{feff}').unwrap_or(source);
    if !src.chars().any(is_unusual_typ_char) {
        return src.to_string();
    }
    use std::fmt::Write as _;
    let mut out = String::with_capacity(src.len() + 64);
    let mut it = src.chars().peekable();
    while let Some(c) = it.next() {
        if c == '`' {
            // 复制整段 raw（n 个反引号开、同长度反引号闭），内部不转义
            let mut n = 1usize;
            while it.peek() == Some(&'`') {
                it.next();
                n += 1;
            }
            for _ in 0..n {
                out.push('`');
            }
            loop {
                let Some(ch) = it.next() else { break };
                if ch == '`' {
                    let mut m = 1usize;
                    while it.peek() == Some(&'`') {
                        it.next();
                        m += 1;
                    }
                    for _ in 0..m {
                        out.push('`');
                    }
                    if m == n {
                        break;
                    }
                } else {
                    out.push(ch);
                }
            }
            continue;
        }
        if is_unusual_typ_char(c) {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

/// 以 UTF-8 读文本文件；非法 UTF-8 字节用 U+FFFD 兜底，避免整个文件读失败
fn read_text_lossy(path: &Path) -> std::io::Result<String> {
    let data = fs::read(path)?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

struct FsWorld {
    root: PathBuf,
    main: FileId,
    /// 注入到主文件开头的行数（默认字体/字号注入时使用；主文件行号需要减回）
    prelude_lines: AtomicUsize,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    sources: Mutex<HashMap<FileId, Source>>,
    files: Mutex<HashMap<FileId, Bytes>>,
    /// 已缓存文件/源文件的 (mtime_ns, len)，用于跨请求校验是否变化
    stamps: Mutex<HashMap<FileId, (u64, u64)>>,
}

impl FsWorld {
    fn new(root: PathBuf, main: FileId, prelude: &str, font_dirs: &[PathBuf]) -> FsWorld {
        let mut fonts: Vec<Font> = Vec::new();
        // 与 typst CLI 一致的嵌入式默认字体（New Computer Modern / Libertinus 等），
        // 否则未显式指定字体的文档会用用户字体兜底，排版与分页都会偏离。
        for data in typst_assets::fonts() {
            let bytes = Bytes::new(data.to_vec());
            for f in Font::iter(bytes) {
                fonts.push(f);
            }
        }
        for dir in font_dirs {
            collect_fonts(dir, 0, &mut fonts);
        }
        Self::new_with_fonts(root, main, prelude, fonts)
    }

    fn new_with_fonts(root: PathBuf, main: FileId, prelude: &str, fonts: Vec<Font>) -> FsWorld {
        let book = FontBook::from_fonts(fonts.iter());

        let mut sources = HashMap::new();
        if !prelude.is_empty() {
            if let Ok(src) = Self::read_source(&root, main) {
                let mut text = String::with_capacity(prelude.len() + src.text().len());
                text.push_str(prelude);
                text.push_str(src.text());
                sources.insert(main, Source::new(main, text));
            }
        }

        FsWorld {
            root,
            main,
            prelude_lines: AtomicUsize::new(prelude.matches('\n').count()),
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            sources: Mutex::new(sources),
            files: Mutex::new(HashMap::new()),
            stamps: Mutex::new(HashMap::new()),
        }
    }

    fn file_stamp(path: &Path) -> Option<(u64, u64)> {
        let md = fs::metadata(path).ok()?;
        if !md.is_file() { return None; }
        let m = md.modified().ok()?
            .duration_since(std::time::UNIX_EPOCH).ok()?
            .as_nanos() as u64;
        Some((m, md.len()))
    }

    /// 更新主文件源码（内容相同则保留原 Source 以命中 comemo 增量缓存）
    fn set_main_source(&self, text: String, prelude_lines: usize) {
        self.prelude_lines.store(prelude_lines, Ordering::Relaxed);
        let mut m = self.sources.lock().unwrap();
        if let Some(cur) = m.get(&self.main) {
            if cur.text() == text { return; }
        }
        m.insert(self.main, Source::new(self.main, text));
    }

    /// 每个请求开始前：按 mtime+size 校验已缓存的非主文件，变化则清掉缓存，下次访问重新读盘
    fn refresh_cached_from_disk(&self) {
        let mut ids: Vec<FileId> = Vec::new();
        {
            let mut seen = std::collections::HashSet::new();
            for k in self.sources.lock().unwrap().keys() {
                if *k != self.main && seen.insert(*k) { ids.push(*k); }
            }
            for k in self.files.lock().unwrap().keys() {
                if seen.insert(*k) { ids.push(*k); }
            }
        }
        for id in ids {
            let Some(path) = self.path_of(id) else { continue; };
            let new_stamp = Self::file_stamp(&path);
            let old = self.stamps.lock().unwrap().get(&id).copied();
            if new_stamp == old { continue; }
            self.sources.lock().unwrap().remove(&id);
            self.files.lock().unwrap().remove(&id);
            self.stamps.lock().unwrap().remove(&id);
        }
    }

    fn path_of(&self, id: FileId) -> Option<PathBuf> {
        if id.root() != &VirtualRoot::Project {
            return None;
        }
        id.vpath().realize(&self.root).ok()
    }

    fn read_source(root: &Path, id: FileId) -> FileResult<Source> {
        let path = if id.root() == &VirtualRoot::Project {
            id.vpath().realize(root).ok()
        } else {
            None
        }
        .ok_or_else(|| FileError::NotFound(PathBuf::from(id.vpath().get_without_slash())))?;
        let text = read_text_lossy(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(path.clone()),
            std::io::ErrorKind::PermissionDenied => FileError::AccessDenied,
            _ => FileError::Other(Some(e.to_string().into())),
        })?;
        Ok(Source::new(id, escape_unusual_typ(&text)))
    }

    /// 某个源文件内，主文件去掉注入行数后的行号
    fn display_line(&self, id: FileId, line0: usize) -> usize {
        let l = if id == self.main {
            line0.saturating_sub(self.prelude_lines.load(Ordering::Relaxed))
        } else {
            line0
        };
        l + 1
    }
}

impl World for FsWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(s) = self.sources.lock().unwrap().get(&id) {
            return Ok(s.clone());
        }
        let src = Self::read_source(&self.root, id)?;
        if let Some(p) = self.path_of(id) {
            if id != self.main {
                if let Some(st) = Self::file_stamp(&p) {
                    self.stamps.lock().unwrap().insert(id, st);
                }
            }
        }
        self.sources.lock().unwrap().insert(id, src.clone());
        Ok(src)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(b) = self.files.lock().unwrap().get(&id) {
            return Ok(b.clone());
        }
        let path = self
            .path_of(id)
            .ok_or_else(|| FileError::NotFound(PathBuf::from(id.vpath().get_without_slash())))?;
        let bytes = fs::read(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(path.clone()),
            std::io::ErrorKind::PermissionDenied => FileError::AccessDenied,
            _ => FileError::Other(Some(e.to_string().into())),
        })?;
        if let Some(st) = Self::file_stamp(&path) {
            self.stamps.lock().unwrap().insert(id, st);
        }
        let b = Bytes::new(bytes);
        self.files.lock().unwrap().insert(id, b.clone());
        Ok(b)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        let secs = offset.map(|d| d.seconds() as i64).unwrap_or(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs() as i64
            + secs;
        let (y, m, d) = civil_from_days(now.div_euclid(86400));
        Datetime::from_ymd(y as i32, m as u8, d as u8)
    }
}

impl IdeWorld for FsWorld {
    fn upcast(&self) -> &dyn World {
        self
    }

    /// 供路径补全使用的仓库文件列表（跳过隐藏目录与 node_modules）
    fn files(&self) -> Vec<FileId> {
        let mut out = Vec::new();
        collect_vfiles(&self.root, &self.root, 0, &mut out);
        out
    }
}

fn collect_vfiles(root: &Path, dir: &Path, depth: usize, out: &mut Vec<FileId>) {
    if depth > 6 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            collect_vfiles(root, &path, depth + 1, out);
        } else if let Ok(canon) = fs::canonicalize(&path) {
            if let Ok(vp) = VirtualPath::virtualize(root, &canon) {
                out.push(RootedPath::new(VirtualRoot::Project, vp).intern());
            }
        }
    }
}

fn collect_fonts(dir: &Path, depth: usize, out: &mut Vec<Font>) {
    if depth > 4 {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };
    let mut names: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    names.sort();
    for p in names {
        if p.is_dir() {
            collect_fonts(&p, depth + 1, out);
        } else {
            let ok = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    let l = e.to_ascii_lowercase();
                    l == "ttf" || l == "otf" || l == "ttc"
                })
                .unwrap_or(false);
            if !ok {
                continue;
            }
            if let Ok(data) = fs::read(&p) {
                let bytes = Bytes::new(data);
                for f in Font::iter(bytes) {
                    out.push(f);
                }
            }
        }
    }
}

/// Howard Hinnant's civil_from_days
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[derive(Clone)]
struct MapEntry {
    file: String,
    line: usize, // 1-based
    col: usize,  // 0-based chars
    page: usize, // 1-based
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// 64 位快速混合（FNV 乘 + 移位），用于页视觉哈希
fn mix64(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x100000001b3);
    *h ^= *h >> 29;
}

fn hash_bytes_visual(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

/// 视觉哈希：包含所有影响页面像素的字段（位置/glyph 形状/颜色/变换/图片/图形），
/// 忽略 span（源码偏移）与 Tag/Link（不影响像素）——源码行号平移或标签变化但画面一致的页可命中缓存。
/// 比 hash128(page)（56 页约 23ms）快一个量级。
fn hash_frame_visual(h: &mut u64, frame: &Frame) {
    for (pos, item) in frame.items() {
        mix64(h, pos.x.to_pt().to_bits());
        mix64(h, pos.y.to_pt().to_bits());
        match item {
            FrameItem::Group(g) => {
                mix64(h, typst::utils::hash128(&g.transform) as u64);
                if let Some(clip) = &g.clip {
                    mix64(h, typst::utils::hash128(clip) as u64);
                }
                hash_frame_visual(h, &g.frame);
            }
            FrameItem::Text(t) => {
                mix64(h, 1);
                mix64(h, t.size.to_pt().to_bits());
                mix64(h, typst::utils::hash128(&t.font) as u64);
                mix64(h, typst::utils::hash128(&t.fill) as u64);
                mix64(h, typst::utils::hash128(&t.stroke) as u64);
                hash_bytes_visual(h, t.text.as_bytes());
                for g in &t.glyphs {
                    mix64(h, g.id as u64);
                    mix64(h, g.x_advance.get().to_bits());
                    mix64(h, g.x_offset.get().to_bits());
                    mix64(h, g.y_advance.get().to_bits());
                    mix64(h, g.y_offset.get().to_bits());
                }
            }
            FrameItem::Shape(s, _) => {
                mix64(h, 2);
                mix64(h, typst::utils::hash128(s) as u64);
            }
            FrameItem::Image(img, size, _) => {
                mix64(h, 3);
                mix64(h, typst::utils::hash128(img) as u64);
                mix64(h, size.x.to_pt().to_bits());
                mix64(h, size.y.to_pt().to_bits());
            }
            FrameItem::Link(_, _) | FrameItem::Tag(_) => {}
        }
    }
}

fn visual_page_hash(page: &typst_layout::Page) -> u64 {
    let mut h = 1469598103934665603u64;
    mix64(&mut h, page.frame.width().to_pt().to_bits());
    mix64(&mut h, page.frame.height().to_pt().to_bits());
    mix64(&mut h, typst::utils::hash128(&page.fill) as u64);
    hash_frame_visual(&mut h, &page.frame);
    h
}

struct Collector<'a> {
    world: &'a FsWorld,
    entries: Vec<MapEntry>,
    /// 每个源文件一次性建立 span 编号 -> (1-based 行, 0-based 列) 索引（相对路径按 FileId 单独intern）。
    /// Source::range/find 每次都会从语法树根重新查找，逐 glyph 调用是 O(n^2)；
    /// 整篇索引一次后，长文档的映射阶段从 ~17s 降到几十毫秒。
    source_index: HashMap<FileId, HashMap<u64, Option<(usize, usize)>>>,
    files: Vec<String>,
    file_ids: HashMap<FileId, usize>,
}

fn index_source(world: &FsWorld, id: FileId) -> HashMap<u64, Option<(usize, usize)>> {
    let mut map = HashMap::new();
    if let Ok(src) = world.source(id) {
        let lines = src.lines();
        let mut stack: Vec<LinkedNode> = vec![LinkedNode::new(src.root())];
        while let Some(node) = stack.pop() {
            let sp = node.span();
            if !sp.is_detached() && sp.id() == Some(id) {
                let range = node.range();
                let v = lines
                    .byte_to_line_column(range.start)
                    .map(|(l0, c0)| (world.display_line(id, l0), c0));
                map.insert(sp.into_raw().get(), v);
            }
            for ch in node.children() {
                stack.push(ch);
            }
        }
    }
    map
}

impl<'a> Collector<'a> {
    fn intern_file(&mut self, fid: FileId) -> usize {
        if let Some(&i) = self.file_ids.get(&fid) {
            return i;
        }
        let rel = fid.vpath().get_without_slash().replace('\\', "/");
        let i = self.files.len();
        self.files.push(rel);
        self.file_ids.insert(fid, i);
        let idx = index_source(self.world, fid);
        self.source_index.insert(fid, idx);
        i
    }

    fn walk_frame(&mut self, frame: &Frame, page: usize, ox: Abs, oy: Abs) {
        for (pos, item) in frame.items() {
            let x = ox + pos.x;
            let y = oy + pos.y;
            match item {
                FrameItem::Group(g) => {
                    let t = &g.transform;
                    let nx = t.sx.of(x) + t.kx.of(y) + t.tx;
                    let ny = t.ky.of(x) + t.sy.of(y) + t.ty;
                    self.walk_frame(&g.frame, page, nx, ny);
                }
                FrameItem::Text(t) => {
                    let size = t.size;
                    let h = (t.size.to_pt() * 1.25).max(1.0);
                    let mut gx = x;
                    let mut run_file: Option<usize> = None;
                    let mut run_line = 0usize;
                    let mut run_col = 0usize;
                    let mut run_x0 = f64::NAN;
                    let mut run_x1 = 0.0f64;
                    let flush = |c: &mut Collector,
                                     run_fi: Option<usize>,
                                     line: usize,
                                     col: usize,
                                     x0: f64,
                                     x1: f64| {
                        if let Some(fi) = run_fi {
                            if x1 > x0 {
                                c.entries.push(MapEntry {
                                    file: c.files[fi].clone(),
                                    line,
                                    col,
                                    page,
                                    x: x0,
                                    y: y.to_pt(),
                                    w: x1 - x0,
                                    h,
                                });
                            }
                        }
                    };
                    for g in &t.glyphs {
                        let adv = g.x_advance.at(size);
                        let gx0 = gx.to_pt();
                        let gx1 = (gx + adv).to_pt();
                        gx += adv;
                        let sp = g.span.0;
                        if sp.is_detached() {
                            continue;
                        }
                        let fid = match sp.id() {
                            Some(id) => id,
                            None => continue,
                        };
                        let key = sp.into_raw().get();
                        // 每 glyph 不做 String 分配：文件按 FileId intern 成小整数索引
                        let fi = match self.file_ids.get(&fid) {
                            Some(&i) => i,
                            None => self.intern_file(fid),
                        };
                        let (line, col0) = match self
                            .source_index
                            .get(&fid)
                            .and_then(|idx| idx.get(&key))
                            .copied()
                            .flatten()
                        {
                            Some(v) => v,
                            None => {
                                let range = match self.world.range(sp) {
                                    Some(r) => r,
                                    None => continue,
                                };
                                let src = match self.world.source(fid) {
                                    Ok(s) => s,
                                    Err(_) => continue,
                                };
                                match src.lines().byte_to_line_column(range.start) {
                                    Some((line0, col0)) => (self.world.display_line(fid, line0), col0),
                                    None => continue,
                                }
                            }
                        };
                        let same = run_file == Some(fi) && run_line == line;
                        if !same {
                            flush(self, run_file, run_line, run_col, run_x0, run_x1);
                            run_file = Some(fi);
                            run_line = line;
                            run_col = col0;
                            run_x0 = gx0;
                            run_x1 = gx1;
                        } else {
                            run_x1 = gx1;
                        }
                    }
                    flush(self, run_file, run_line, run_col, run_x0, run_x1);
                }
                FrameItem::Shape(_, _) => {}
                FrameItem::Image(_, _, _) => {}
                FrameItem::Link(_, _) => {}
                FrameItem::Tag(_) => {}
            }
        }
    }
}

struct CompileArgs {
    root: PathBuf,
    main: PathBuf,
    pdf: PathBuf,
    map: PathBuf,
    font_dirs: Vec<PathBuf>,
    default_font: String,
    default_size: Option<f64>,
}

fn parse_args(args: &[String]) -> Result<CompileArgs, String> {
    let mut root: Option<PathBuf> = None;
    let mut main: Option<PathBuf> = None;
    let mut pdf: Option<PathBuf> = None;
    let mut map: Option<PathBuf> = None;
    let mut font_dirs: Vec<PathBuf> = Vec::new();
    let mut default_font = String::new();
    let mut default_size: Option<f64> = None;

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut next = |name: &str| -> Result<String, String> {
            if i + 1 >= args.len() {
                return Err(format!("缺少参数值：{name}"));
            }
            i += 1;
            Ok(args[i].clone())
        };
        match a {
            "--root" => root = Some(PathBuf::from(next(a)?)),
            "--main" => main = Some(PathBuf::from(next(a)?)),
            "--pdf" => pdf = Some(PathBuf::from(next(a)?)),
            "--map" => map = Some(PathBuf::from(next(a)?)),
            "--font-path" => font_dirs.push(PathBuf::from(next(a)?)),
            "--default-font" => default_font = next(a)?,
            "--default-size" => {
                let v = next(a)?;
                default_size = Some(v.parse::<f64>().map_err(|_| format!("无效字号：{v}"))?);
            }
            other => return Err(format!("未知参数：{other}")),
        }
        i += 1;
    }

    let root = root.ok_or("缺少 --root")?;
    let main = main.ok_or("缺少 --main")?;
    let pdf = pdf.ok_or("缺少 --pdf")?;
    let map = map.unwrap_or_else(|| PathBuf::from(format!("{}.map2", pdf.display())));
    Ok(CompileArgs {
        root,
        main,
        pdf,
        map,
        font_dirs,
        default_font,
        default_size,
    })
}

/// 文档是否已显式 `#set text(... size:)` / `font:`（粗略扫描，不解析语法树）
fn has_explicit_text_set(text: &str, key: &str) -> bool {
    let bytes = text.as_bytes();
    let mut from = 0usize;
    while let Some(idx) = text[from..].find("#set") {
        let start = from + idx;
        from = start + 4;
        let after_set = &text[start + 4..];
        let trimmed = after_set.trim_start();
        if !trimmed.starts_with("text") {
            continue;
        }
        let after_text = &trimmed[4..];
        if !(after_text.starts_with(|c: char| c.is_whitespace()) || after_text.starts_with('(')) {
            continue;
        }
        if let Some(open) = trimmed.find('(') {
            let mut depth = 0i32;
            let mut end = trimmed.len();
            for (k, ch) in trimmed[open..].char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + k;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let seg = &trimmed[open..end.min(trimmed.len())];
            if seg.contains(key) {
                return true;
            }
        }
    }
    let _ = bytes;
    false
}

fn build_prelude(world_text: &str, default_font: &str, default_size: Option<f64>) -> String {
    let mut out = String::new();
    if let Some(sz) = default_size {
        if sz > 0.0 && !has_explicit_text_set(world_text, "size") {
            out.push_str(&format!("#set text(size: {}pt)\n", fmt_num(sz)));
        }
    }
    if !default_font.trim().is_empty() && !has_explicit_text_set(world_text, "font") {
        let esc = default_font.trim().replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("#set text(font: \"{}\")\n", esc));
    }
    out
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{}", v)
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn diagnostic_json(world: &FsWorld, d: &SourceDiagnostic) -> String {
    let sev = match d.severity {
        typst::diag::Severity::Error => "error",
        typst::diag::Severity::Warning => "warning",
    };
    let mut file = String::new();
    let mut line = 0usize;
    let mut col = 0usize;
    if let Some(id) = d.span.id() {
        file = id.vpath().get_without_slash().replace('\\', "/");
        if let Some(range) = world.range(d.span) {
            if let Ok(src) = world.source(id) {
                if let Some((l0, c0)) = src.lines().byte_to_line_column(range.start) {
                    line = world.display_line(id, l0);
                    col = c0;
                }
            }
        }
    }
    format!(
        "{{\"severity\":\"{}\",\"file\":\"{}\",\"line\":{},\"col\":{},\"message\":\"{}\"}}",
        sev,
        json_escape(&file),
        line,
        col,
        json_escape(&d.message)
    )
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = path.with_file_name(format!(
        "{}.tmp.{}.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("out"),
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[derive(Clone)]
struct CompileCacheEntry {
    fp: String,
    out: String,
    dur: u64,
    compile_ms: u64,
    map_ms: u64,
    pdf_ms: u64,
    pdf_len: u64,
    pdf_mtime: u64,
    map_len: u64,
    map_mtime: u64,
}

static COMPILE_CACHE: Mutex<Option<CompileCacheEntry>> = Mutex::new(None);

/// 版面级缓存：输入变了但排版结果（PagedDocument 哈希）与上次完全一致时，
/// 磁盘上的 PDF 仍与本次版面一致，可跳过整份 PDF 导出（map 仍按新源码重建）。
#[derive(Clone)]
struct DocCacheEntry {
    doc_hash: u128,
    pdf_len: u64,
    pdf_mtime: u64,
}

static DOC_CACHE: Mutex<Option<DocCacheEntry>> = Mutex::new(None);

/// 页面级映射缓存：按页哈希复用上一轮的同步映射条目（未受编辑影响的前置页面不再重扫 Frame）。
static MAP_PAGE_CACHE: Mutex<Option<Vec<(u64, Vec<MapEntry>)>>> = Mutex::new(None);
static LAST_MAIN_LINES: AtomicUsize = AtomicUsize::new(usize::MAX);

/// 缓存回放时改写耗时字段（原耗时保留在缓存里，展示用本次真实耗时；cached/reusedDoc 标出复用类型）。
fn replay_out(line: &str, old: (u64, u64, u64, u64), new: (u64, u64, u64, u64), flag: &str) -> String {
    let mut s = line.to_string();
    let pairs = [
        ("durationMs", old.0, new.0),
        ("compileMs", old.1, new.1),
        ("mapMs", old.2, new.2),
        ("pdfMs", old.3, new.3),
    ];
    for (k, o, n) in pairs {
        let from = format!("\"{}\":{},", k, o);
        let to = format!("\"{}\":{},", k, n);
        if let Some(pos) = s.find(&from) {
            s.replace_range(pos..pos + from.len(), &to);
        }
    }
    if !flag.is_empty() {
        let head = "{\"ok\":true,";
        if let Some(p) = s.find(head) {
            let ins = format!("{{\"ok\":true,\"{}\":true,", flag);
            s.replace_range(p..p + head.len(), &ins);
        }
    }
    s
}

fn fnv_mix(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h ^= x as u64;
        *h = h.wrapping_mul(1099511628211u64);
    }
}

fn file_len_mtime(path: &Path) -> Option<(u64, u64)> {
    let md = fs::metadata(path).ok()?;
    let mt = md.modified().ok()?
        .duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64;
    Some((md.len(), mt))
}

/// 编译结果指纹：主文件全文 + 输出路径 + 默认字体/字号 + prelude 行数 + 已缓存其它文件戳
fn compile_fingerprint(world: &FsWorld, main_all_text: &str, prelude_lines: usize, args: &CompileArgs) -> String {
    let mut h: u64 = 1469598103934665603u64;
    fnv_mix(&mut h, main_all_text.as_bytes());
    fnv_mix(&mut h, args.pdf.to_string_lossy().as_bytes());
    fnv_mix(&mut h, args.map.to_string_lossy().as_bytes());
    fnv_mix(&mut h, args.default_font.as_bytes());
    if let Some(sz) = args.default_size {
        fnv_mix(&mut h, &sz.to_bits().to_le_bytes());
    }
    fnv_mix(&mut h, &prelude_lines.to_le_bytes());
    let mut stamps: Vec<(String, (u64, u64))> = world.stamps.lock().unwrap().iter()
        .map(|(id, st)| (format!("{:?}", id), *st)).collect();
    stamps.sort();
    for (k, st) in stamps {
        fnv_mix(&mut h, k.as_bytes());
        fnv_mix(&mut h, &st.0.to_le_bytes());
        fnv_mix(&mut h, &st.1.to_le_bytes());
    }
    format!("{:016x}", h)
}

fn run_compile(args: &CompileArgs) -> i32 {
    let mut out = String::new();
    let code = run_compile_inner(args, &mut out, None, CompileMode::Full, None);
    print!("{}", out);
    code
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompileMode {
    /// 传统整包导出：编译 + map + 整份 PDF 写盘
    Full,
    /// 页模式（快速模式）：编译 + map，不写 PDF；保留每页 Frame 到内存供按页光栅化
    Pages,
}

/// 页模式编译产物（供 serve 内存保留，按需渲染单页）
struct PageSnapshot {
    pages: Vec<typst_layout::Page>,
    hashes: Vec<u64>,
    sizes: Vec<(f32, f32)>,
}

impl PageSnapshot {
    fn empty() -> Self {
        PageSnapshot { pages: Vec::new(), hashes: Vec::new(), sizes: Vec::new() }
    }
}

/// serve 常驻进程内的页分区缓存：页 Frame + 已渲染页 PNG（按 页哈希+目标宽度 缓存，LRU 上限 48MB）。
struct PageStore {
    snapshot: PageSnapshot,
    images: HashMap<(u64, u32), Vec<u8>>,
    lru: Vec<(u64, u32)>,
    bytes: usize,
    /// PNG 缓存上限（字节）：默认 128MB，可由 app「预期内存容量」设置经 cacheBytes/bytes 覆盖
    max_bytes: usize,
}

const DEFAULT_PAGE_IMAGE_CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;

/// 快速 PNG 编码：tiny-skia 自带的 encode_png 用默认自适应过滤+默认压缩，整页文本要 110–130ms；
/// 改用 Sub 过滤 + Fast 压缩，几十 ms 级即可（体积略大，正好配合内存页缓存与一次性请求）。
fn encode_page_png(pix: &tiny_skia::Pixmap) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let mut buf: Vec<u8> = Vec::new();
    let enc = image::codecs::png::PngEncoder::new_with_quality(
        &mut buf,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Sub,
    );
    enc.write_image(pix.data(), pix.width(), pix.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

impl PageStore {
    fn new(snapshot: PageSnapshot, max_bytes: usize) -> Self {
        let mut st = PageStore {
            snapshot,
            images: HashMap::new(),
            lru: Vec::new(),
            bytes: 0,
            max_bytes: if max_bytes > 0 { max_bytes } else { DEFAULT_PAGE_IMAGE_CACHE_MAX_BYTES },
        };
        st.gc();
        st
    }

    fn set_max_bytes(&mut self, max_bytes: usize) {
        if max_bytes > 0 {
            self.max_bytes = max_bytes;
            self.trim();
        }
    }

    /// 对齐到新一版文档：删掉不再存在的页哈希对应的位图，保留复用页的缓存
    fn replace_snapshot(&mut self, snapshot: PageSnapshot) {
        self.snapshot = snapshot;
        self.gc();
    }

    fn gc(&mut self) {
        let keep: std::collections::HashSet<u64> = self.snapshot.hashes.iter().copied().collect();
        self.images.retain(|k, _| keep.contains(&k.0));
        self.lru.retain(|k| self.images.contains_key(k));
        self.bytes = self.images.values().map(|v| v.len()).sum();
        self.trim();
    }

    fn trim(&mut self) {
        while self.bytes > self.max_bytes && !self.lru.is_empty() {
            let old = self.lru.remove(0);
            if let Some(v) = self.images.remove(&old) {
                self.bytes = self.bytes.saturating_sub(v.len());
            }
        }
    }

    fn touch(&mut self, key: (u64, u32)) {
        self.lru.retain(|k| *k != key);
        self.lru.push(key);
    }
}

fn run_compile_inner(
    args: &CompileArgs,
    out: &mut String,
    pre_world: Option<&FsWorld>,
    mode: CompileMode,
    page_out: Option<&mut PageSnapshot>,
) -> i32 {
    let t0 = Instant::now();

    let root = match fs::canonicalize(&args.root) {
        Ok(p) => p,
        Err(e) => {
            emitln!(out, 
                "{{\"ok\":false,\"durationMs\":0,\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"root 不存在：{}\"}}]}}",
                json_escape(&e.to_string())
            );
            return 2;
        }
    };

    // 主文件：允许绝对路径或相对 root 的路径
    let main_abs = if args.main.is_absolute() {
        args.main.clone()
    } else {
        root.join(&args.main)
    };
    let main_abs = match fs::canonicalize(&main_abs) {
        Ok(p) => p,
        Err(e) => {
            emitln!(out, 
                "{{\"ok\":false,\"durationMs\":0,\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"主文件不存在：{}\"}}]}}",
                json_escape(&e.to_string())
            );
            return 2;
        }
    };
    let main_vpath = match VirtualPath::virtualize(&root, &main_abs) {
        Ok(v) => v,
        Err(_) => {
            emitln!(out, 
                "{{\"ok\":false,\"durationMs\":0,\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"主文件不在 root 目录内\"}}]}}"
            );
            return 2;
        }
    };
    let main_id = RootedPath::new(VirtualRoot::Project, main_vpath).intern();

    let main_text = match read_text_lossy(&main_abs) {
        Ok(t) => escape_unusual_typ(&t),
        Err(e) => {
            emitln!(out, 
                "{{\"ok\":false,\"durationMs\":0,\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"读取主文件失败：{}\"}}]}}",
                json_escape(&e.to_string())
            );
            return 2;
        }
    };

    let prelude = build_prelude(&main_text, &args.default_font, args.default_size);

    // 字体目录：显式传入的 + root/fonts + root/../Fonts（若存在）
    let mut font_dirs = args.font_dirs.clone();
    let root_fonts = root.join("fonts");
    if root_fonts.is_dir() {
        font_dirs.push(root_fonts);
    }
    if let Some(parent) = root.parent() {
        let shared = parent.join("Fonts");
        if shared.is_dir() {
            font_dirs.push(shared);
        }
    }

    // 常驻 serve 复用同一个 FsWorld（书目/Library 已构建；主文件源码按内容增量更新，
    // 其余文件按 mtime 刷新），让 comemo 增量缓存跨请求命中；一次性调用仍临时新建。
    let world_owned: Option<FsWorld>;
    let world: &FsWorld = match pre_world {
        Some(w) => {
            w.refresh_cached_from_disk();
            let mut text = String::with_capacity(prelude.len() + main_text.len());
            text.push_str(&prelude);
            text.push_str(&main_text);
            w.set_main_source(text, prelude.matches('\n').count());
            w
        }
        None => {
            world_owned = Some(FsWorld::new(root.clone(), main_id, &prelude, &font_dirs));
            world_owned.as_ref().unwrap()
        }
    };

    // 输入完全未变且输出文件仍在：直接复用上次编译结果（不再跑编译/排版/PDF 导出）
    // 页模式不复用（需要更新内存页快照并返回页哈希/尺寸）
    if pre_world.is_some() && mode == CompileMode::Full {
        let mut all_text = String::with_capacity(prelude.len() + main_text.len());
        all_text.push_str(&prelude);
        all_text.push_str(&main_text);
        let fp = compile_fingerprint(world, &all_text, prelude.matches('\n').count(), args);
        if let Ok(g) = COMPILE_CACHE.lock() {
            if let Some(e) = g.as_ref() {
                if e.fp == fp {
                    let pdf_ok = file_len_mtime(&args.pdf).map(|(l, m)| l == e.pdf_len && m == e.pdf_mtime).unwrap_or(false);
                    let map_ok = file_len_mtime(&args.map).map(|(l, m)| l == e.map_len && m == e.map_mtime).unwrap_or(false);
                    if pdf_ok && map_ok {
                        let actual = t0.elapsed().as_millis() as u64;
                        let line = replay_out(
                            &e.out,
                            (e.dur, e.compile_ms, e.map_ms, e.pdf_ms),
                            (actual, 0, 0, 0),
                            "cached",
                        );
                        out.push_str(&line);
                        out.push('\n');
                        return 0;
                    }
                }
            }
        }
    }

    let warned = typst::compile::<PagedDocument>(world);
    let compile_ms = t0.elapsed().as_millis();
    let mut diags: Vec<String> = warned
        .warnings
        .iter()
        .map(|d| diagnostic_json(world, d))
        .collect();

    match warned.output {
        Ok(doc) => {
            let pages = doc.pages().len();
            let t_doc_hash = Instant::now();
            // 页模式不导出 PDF：既不需要整份文档哈希（实测 56 页文档 hash128(&doc) 约 20~30ms），
            // 也不走 PDF 复用缓存；页哈希在下面单独按页计算（<1ms）。
            let doc_hash = if mode == CompileMode::Pages { 0u128 } else { hash128(&doc) };
            let doc_hash_ms = t_doc_hash.elapsed().as_millis();

            // 0) 版面级复用：主文变了但排版结果与上次逐页一致（如仅插入空行/注释，版面不变），
            //    磁盘上的 PDF 仍与本次版面一致 → 跳过整份 PDF 导出。
            //    注意 map 必须按本次源码重建：版面没变但行号/偏移会平移，不能直接沿用旧 map。
            let reuse_pdf = if mode == CompileMode::Pages { false } else if pre_world.is_some() {
                if let Ok(g) = DOC_CACHE.lock() {
                    match g.as_ref() {
                        Some(e) if e.doc_hash == doc_hash => {
                            file_len_mtime(&args.pdf).map(|(l, m)| l == e.pdf_len && m == e.pdf_mtime).unwrap_or(false)
                        }
                        _ => false,
                    }
                } else { false }
            } else { false };

            // 1) 同步映射：遍历每页 Frame（一次编译的副产物）；
            //    未变化页面（Page 哈希一致且页数不变）直接复用上次的映射条目。
            //    版面虽同但源码变了（reuse_pdf）时不复用，确保行号按新源码重算。
            let t_map_build = Instant::now();
            let page_hashes: Vec<u64> = doc.pages().iter().map(visual_page_hash).collect();
            let hash_ms = t_map_build.elapsed().as_millis();
            let t_walk = Instant::now();
            let mut walked_pages = 0usize;
            let mut reused_pages = 0usize;
            let mut col = Collector {
                world,
                entries: Vec::new(),
                source_index: HashMap::new(),
                files: Vec::new(),
                file_ids: HashMap::new(),
            };
            let prev_pages: Vec<(u64, Vec<MapEntry>)> = MAP_PAGE_CACHE
                .lock().ok().and_then(|g| g.clone()).unwrap_or_default();
            let main_lines = main_text.matches('\n').count() + 1;
            let same_lines = LAST_MAIN_LINES.swap(main_lines, Ordering::Relaxed) == main_lines;
            let can_reuse_pages = prev_pages.len() == pages && !reuse_pdf && same_lines;
            let mut entries: Vec<MapEntry> = Vec::new();
            let mut new_page_cache: Vec<(u64, Vec<MapEntry>)> = Vec::with_capacity(pages);
            for (i, page) in doc.pages().iter().enumerate() {
                let ph = page_hashes[i];
                if can_reuse_pages && prev_pages[i].0 == ph {
                    let pe = prev_pages[i].1.clone();
                    entries.extend(pe.iter().cloned());
                    new_page_cache.push((ph, pe));
                    reused_pages += 1;
                } else {
                    col.entries.clear();
                    col.walk_frame(&page.frame, i + 1, Abs::zero(), Abs::zero());
                    let pe = std::mem::take(&mut col.entries);
                    entries.extend(pe.iter().cloned());
                    new_page_cache.push((ph, pe));
                    walked_pages += 1;
                }
            }
            let walk_ms = t_walk.elapsed().as_millis();
            if let Ok(mut g) = MAP_PAGE_CACHE.lock() {
                *g = Some(new_page_cache);
            }
            let t_fmt = Instant::now();
            entries.sort_by(|a, b| {
                a.file
                    .cmp(&b.file)
                    .then(a.line.cmp(&b.line))
                    .then(a.col.cmp(&b.col))
                    .then(a.page.cmp(&b.page))
                    .then(a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
            });
            // 合并同一 (file,line,col,page) 且在 y 上相邻的碎片，控制体积
            let mut merged: Vec<MapEntry> = Vec::with_capacity(entries.len());
            for e in entries {
                if let Some(last) = merged.last_mut() {
                    let same_line = last.file == e.file
                        && last.line == e.line
                        && last.page == e.page
                        && (last.y - e.y).abs() < 0.75
                        && e.x >= last.x
                        && e.x <= last.x + last.w + 4.0;
                    if same_line {
                        let right = (e.x + e.w).max(last.x + last.w);
                        last.w = right - last.x;
                        last.h = last.h.max(e.h);
                        continue;
                    }
                }
                merged.push(e);
            }

            let mut map_text = String::with_capacity(64 + merged.len() * 48);
            map_text.push_str(MAP_HEADER);
            map_text.push('\n');
            map_text.push_str("file\tline\tcol\tpage\tx\ty\tw\th\n");
            for e in &merged {
                map_text.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\n",
                    e.file, e.line, e.col, e.page, e.x, e.y, e.w, e.h
                ));
            }

            let format_ms = t_fmt.elapsed().as_millis();
            let map_ms = t0.elapsed().as_millis() - compile_ms;
            let t_write = Instant::now();
            if let Err(e) = atomic_write(&args.map, map_text.as_bytes()) {
                emitln!(out, 
                    "{{\"ok\":false,\"durationMs\":{},\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"写 map 失败：{}\"}}]}}",
                    t0.elapsed().as_millis(),
                    json_escape(&e.to_string())
                );
                return 1;
            }
            let map_write_ms = t_write.elapsed().as_millis();
            // 页模式：不导出 PDF，把每页 Frame 留在内存供阅读器按页取图
            if mode == CompileMode::Pages {
                let mut snap = PageSnapshot::empty();
                let mut hash_json = String::new();
                let mut size_json = String::new();
                for (i, page) in doc.pages().iter().enumerate() {
                    let h = page_hashes[i];
                    let w_pt = page.frame.width().to_pt() as f32;
                    let h_pt = page.frame.height().to_pt() as f32;
                    snap.hashes.push(h);
                    snap.sizes.push((w_pt, h_pt));
                    snap.pages.push(page.clone());
                    if i > 0 { hash_json.push(','); size_json.push(','); }
                    hash_json.push_str(&format!("\"{:016x}\"", h));
                    size_json.push_str(&format!("[{:.2},{:.2}]", w_pt, h_pt));
                }
                if let Some(slot) = page_out {
                    *slot = snap;
                }
                let dur = t0.elapsed().as_millis();
                emitln!(out,
                    "{{\"ok\":true,\"mode\":\"pages\",\"durationMs\":{},\"compileMs\":{},\"mapMs\":{},\"pdfMs\":0,\"pdfPath\":\"{}\",\"mapPath\":\"{}\",\"pages\":{},\"entries\":{},\"bytes\":0,\"fontCount\":{},\"preludeLines\":{},\"pageHashes\":[{}],\"pageSizes\":[{}],\"docHashMs\":{},\"hashMs\":{},\"walkMs\":{},\"formatMs\":{},\"mapWriteMs\":{},\"reusedPages\":{},\"walkedPages\":{},\"diagnostics\":[{}]}}",
                    dur,
                    compile_ms,
                    map_ms,
                    json_escape(&args.pdf.to_string_lossy()),
                    json_escape(&args.map.to_string_lossy()),
                    pages,
                    merged.len(),
                    world.fonts.len(),
                    world.prelude_lines.load(Ordering::Relaxed),
                    hash_json,
                    size_json,
                    doc_hash_ms,
                    hash_ms,
                    walk_ms,
                    format_ms,
                    map_write_ms,
                    reused_pages,
                    walked_pages,
                    diags.join(",")
                );
                return 0;
            }
            // 2) 同一份 Document 导出 PDF（版面未变时直接沿用磁盘上的旧 PDF，跳过导出）
            let mut pdf_len: usize = 0;
            if reuse_pdf {
                pdf_len = fs::metadata(&args.pdf).map(|m| m.len() as usize).unwrap_or(0);
            } else {
                let pdf_bytes = match typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default()) {
                    Ok(b) => b,
                    Err(errs) => {
                        for d in &errs {
                            diags.push(diagnostic_json(world, d));
                        }
                        let dur = t0.elapsed().as_millis();
                        emitln!(out, 
                            "{{\"ok\":false,\"durationMs\":{},\"diagnostics\":[{}]}}",
                            dur,
                            diags.join(",")
                        );
                        return 1;
                    }
                };
                pdf_len = pdf_bytes.len();
                if let Err(e) = atomic_write(&args.pdf, &pdf_bytes) {
                    emitln!(out, 
                        "{{\"ok\":false,\"durationMs\":{},\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"写 PDF 失败：{}\"}}]}}",
                        t0.elapsed().as_millis(),
                        json_escape(&e.to_string())
                    );
                    return 1;
                }
            }

            let dur = t0.elapsed().as_millis();
            let pdf_ms = if reuse_pdf { 0 } else { dur - compile_ms - map_ms };
            let reuse_flag = if reuse_pdf { "\"reusedDoc\":true," } else { "" };
            let ok_line = format!(
                "{{\"ok\":true,{}\"durationMs\":{},\"compileMs\":{},\"mapMs\":{},\"pdfMs\":{},\"pdfPath\":\"{}\",\"mapPath\":\"{}\",\"pages\":{},\"entries\":{},\"bytes\":{},\"fontCount\":{},\"preludeLines\":{},\"diagnostics\":[{}]}}",
                reuse_flag,
                dur,
                compile_ms,
                map_ms,
                pdf_ms,
                json_escape(&args.pdf.to_string_lossy()),
                json_escape(&args.map.to_string_lossy()),
                pages,
                merged.len(),
                pdf_len,
                world.fonts.len(),
                world.prelude_lines.load(Ordering::Relaxed),
                diags.join(",")
            );
            emitln!(out, "{}", ok_line);
            // 记录本次成功结果供输入未变 / 版面未变时直接复用
            if pre_world.is_some() {
                let mut all_text = String::with_capacity(prelude.len() + main_text.len());
                all_text.push_str(&prelude);
                all_text.push_str(&main_text);
                let fp = compile_fingerprint(world, &all_text, prelude.matches('\n').count(), args);
                if let (Some((pl, pm)), Some((ml, mm))) = (file_len_mtime(&args.pdf), file_len_mtime(&args.map)) {
                    if let Ok(mut g) = COMPILE_CACHE.lock() {
                        *g = Some(CompileCacheEntry {
                            fp, out: ok_line.clone(),
                            dur: dur as u64, compile_ms: compile_ms as u64,
                            map_ms: map_ms as u64, pdf_ms: pdf_ms as u64,
                            pdf_len: pl, pdf_mtime: pm, map_len: ml, map_mtime: mm,
                        });
                    }
                    if let Ok(mut g) = DOC_CACHE.lock() {
                        *g = Some(DocCacheEntry {
                            doc_hash,
                            pdf_len: pl, pdf_mtime: pm,
                        });
                    }
                }
            }
            0
        }
        Err(errors) => {
            for d in &errors {
                diags.push(diagnostic_json(world, d));
            }
            let dur = t0.elapsed().as_millis();
            emitln!(out, 
                "{{\"ok\":false,\"durationMs\":{},\"diagnostics\":[{}]}}",
                dur,
                diags.join(",")
            );
            1
        }
    }
}

struct IdeArgs {
    action: String,
    root: String,
    main: String,
    pos: usize,
    explicit: bool,
    overlay: Option<String>,
    font_dirs: Vec<String>,
}

fn parse_ide_args(args: &[String]) -> Result<IdeArgs, String> {
    let mut a = IdeArgs {
        action: String::new(),
        root: String::new(),
        main: String::new(),
        pos: 0,
        explicit: false,
        overlay: None,
        font_dirs: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let k = args[i].as_str();
        match k {
            "--action" | "--root" | "--main" | "--pos" | "--overlay" | "--font-path" => {
                if i + 1 >= args.len() {
                    return Err(format!("参数 {} 缺少取值", k));
                }
                let v = args[i + 1].clone();
                match k {
                    "--action" => a.action = v,
                    "--root" => a.root = v,
                    "--main" => a.main = v,
                    "--pos" => a.pos = v.parse::<usize>().map_err(|_| format!("--pos 非法：{v}"))?,
                    "--overlay" => a.overlay = Some(v),
                    "--font-path" => a.font_dirs.push(v),
                    _ => {}
                }
                i += 2;
            }
            "--explicit" => {
                if i + 1 >= args.len() {
                    return Err("--explicit 缺少取值".to_string());
                }
                let v = args[i + 1].as_str();
                a.explicit = v == "1" || v.eq_ignore_ascii_case("true");
                i += 2;
            }
            other => return Err(format!("未知参数：{}", other)),
        }
    }
    if a.action.is_empty() {
        return Err("缺少 --action（check|complete）".to_string());
    }
    if a.root.is_empty() || a.main.is_empty() {
        return Err("缺少 --root 或 --main".to_string());
    }
    Ok(a)
}

fn completion_kind_str(k: &CompletionKind) -> &'static str {
    match k {
        CompletionKind::Syntax => "syntax",
        CompletionKind::Func => "func",
        CompletionKind::Type => "type",
        CompletionKind::Param => "param",
        CompletionKind::Constant => "constant",
        CompletionKind::Path => "path",
        CompletionKind::Package => "package",
        CompletionKind::Label => "label",
        CompletionKind::Font => "font",
        CompletionKind::Symbol(_) => "symbol",
    }
}

fn ide_fail(msg: &str) -> String {
    format!(
        "{{\"ok\":false,\"from\":0,\"items\":[],\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"{}\"}}]}}",
        json_escape(msg)
    )
}

fn completion_prefix_match(label: &str, apply: &str, prefix: &str) -> (bool, bool) {
    // 返回 (忽略大小写前缀命中, 区分大小写前缀命中)
    let lower = prefix.to_lowercase();
    let lab_ci = label.to_lowercase().starts_with(&lower);
    let app_ci = apply.to_lowercase().starts_with(&lower);
    if !lab_ci && !app_ci {
        return (false, false);
    }
    let cs = label.starts_with(prefix) || apply.starts_with(prefix);
    (true, cs)
}

fn filter_completions<'a>(items: &'a [Completion], prefix: &str) -> Vec<&'a Completion> {
    if prefix.is_empty() {
        // 空前缀：保留 typst-ide 的顺序（上下文相关项如参数往往在前），截断
        return items.iter().take(60).collect();
    }
    let mut out: Vec<(bool, bool, &Completion)> = Vec::new();
    for c in items {
        let label = c.label.as_str();
        let apply = c.apply.as_ref().map(|s| s.as_str()).unwrap_or(label);
        let (ci, cs) = completion_prefix_match(label, apply, prefix);
        if ci {
            out.push((cs, c.kind == CompletionKind::Param, c));
        }
    }
    // 区分大小写命中优先、参数优先，其次较长前缀越短候选靠前
    out.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.label.len().cmp(&b.2.label.len()))
            .then_with(|| a.2.label.cmp(&b.2.label))
    });
    out.into_iter().take(60).map(|x| x.2).collect()
}

fn run_ide(args: &IdeArgs) -> i32 {
    let mut out = String::new();
    let code = run_ide_inner(args, &mut out, None);
    print!("{}", out);
    code
}

fn run_ide_inner(args: &IdeArgs, obuf: &mut String, pre_world: Option<&FsWorld>) -> i32 {
    let t0 = Instant::now();
    let root = match fs::canonicalize(&args.root) {
        Ok(p) => p,
        Err(e) => { emitln!(obuf, "{}", ide_fail(&format!("root 不存在：{}", e))); return 2; }
    };
    let main_abs = if Path::new(&args.main).is_absolute() {
        PathBuf::from(&args.main)
    } else {
        root.join(&args.main)
    };
    let main_abs = match fs::canonicalize(&main_abs) {
        Ok(p) => p,
        Err(e) => { emitln!(obuf, "{}", ide_fail(&format!("主文件不存在：{}", e))); return 2; }
    };
    let main_vpath = match VirtualPath::virtualize(&root, &main_abs) {
        Ok(v) => v,
        Err(_) => { emitln!(obuf, "{}", ide_fail("主文件不在 root 目录内")); return 2; }
    };
    let main_id = RootedPath::new(VirtualRoot::Project, main_vpath).intern();

    let mut font_dirs: Vec<PathBuf> = args.font_dirs.iter().map(PathBuf::from).collect();
    let root_fonts = root.join("fonts");
    if root_fonts.is_dir() {
        font_dirs.push(root_fonts);
    }
    // 不注入 prelude：ide 的行列/字节偏移必须与原文一致。
    // 常驻 serve 复用持久 FsWorld（主文件源码来自 overlay 或磁盘，其余文件按 mtime 刷新）。
    let world_owned: Option<FsWorld>;
    let world: &FsWorld = match pre_world {
        Some(w) => {
            w.refresh_cached_from_disk();
            let src_res: Result<String, String> = match &args.overlay {
                Some(ov) => fs::read_to_string(ov).map_err(|e| format!("读取 overlay 失败：{}", e)),
                None => fs::read_to_string(&main_abs).map_err(|e| format!("读取主文件源码失败：{}", e)),
            };
            match src_res {
                Ok(text) => { w.set_main_source(text, 0); w }
                Err(msg) => { emitln!(obuf, "{}", ide_fail(&msg)); return 2; }
            }
        }
        None => {
            world_owned = Some(FsWorld::new(root.clone(), main_id, "", &font_dirs));
            let w = world_owned.as_ref().unwrap();
            if let Some(ov) = &args.overlay {
                match fs::read_to_string(ov) {
                    Ok(text) => w.set_main_source(text, 0),
                    Err(e) => { emitln!(obuf, "{}", ide_fail(&format!("读取 overlay 失败：{}", e))); return 2; }
                }
            }
            w
        }
    };

    match args.action.as_str() {
        "check" => {
            let warned = typst::compile::<PagedDocument>(world);
            let mut diags: Vec<String> = warned
                .warnings
                .iter()
                .map(|d| diagnostic_json(world, d))
                .collect();
            if let Err(errs) = &warned.output {
                for d in errs {
                    diags.push(diagnostic_json(world, d));
                }
            }
            emitln!(obuf, 
                "{{\"ok\":{},\"durationMs\":{},\"diagnostics\":[{}]}}",
                if diags.iter().all(|d| !d.contains("\"error\"")) { "true" } else { "false" },
                t0.elapsed().as_millis(),
                diags.join(",")
            );
            0
        }
        "complete" => {
            let src = match world.source(main_id) {
                Ok(s) => s,
                Err(_) => { emitln!(obuf, "{}", ide_fail("读取主文件源码失败")); return 2; }
            };
            let mut pos = args.pos;
            let text = src.text();
            if pos > text.len() {
                pos = text.len();
            }
            while pos > 0 && !text.is_char_boundary(pos) {
                pos -= 1;
            }
            // 可选拿到编译输出以增强标签补全；失败则不强求
            let compiled = typst::compile::<PagedDocument>(world).output.ok();
            let out: Option<&dyn typst::foundations::Output> = match &compiled {
                Some(doc) => Some(doc as &dyn typst::foundations::Output),
                None => None,
            };
            match autocomplete(world, out, &src, pos, args.explicit) {
                Some((from, items)) => {
                    // typst-ide 返回未按前缀过滤的全量候选（可能 400+ 条）；
                    // 这里按 [from..pos] 文本做前缀过滤与排序，并截断，减小返回体积。
                    let prefix = if from <= pos && pos <= text.len() {
                        text.get(from..pos).unwrap_or("")
                    } else {
                        ""
                    };
                    let filtered = filter_completions(&items, prefix);
                    let arr: Vec<String> = filtered
                        .iter()
                        .map(|c: &&Completion| {
                            format!(
                                "{{\"kind\":\"{}\",\"label\":\"{}\",\"apply\":\"{}\",\"detail\":\"{}\"}}",
                                completion_kind_str(&c.kind),
                                json_escape(c.label.as_str()),
                                json_escape(c.apply.as_ref().map(|s| s.as_str()).unwrap_or(c.label.as_str())),
                                json_escape(c.detail.as_ref().map(|s| s.as_str()).unwrap_or(""))
                            )
                        })
                        .collect();
                    emitln!(obuf, 
                        "{{\"ok\":true,\"from\":{},\"durationMs\":{},\"items\":[{}]}}",
                        from,
                        t0.elapsed().as_millis(),
                        arr.join(",")
                    );
                }
                None => {
                    emitln!(obuf, 
                        "{{\"ok\":true,\"from\":{},\"durationMs\":{},\"items\":[]}}",
                        pos,
                        t0.elapsed().as_millis()
                    );
                }
            }
            0
        }
        other => { emitln!(obuf, "{}", ide_fail(&format!("不支持的 action：{}（仅 check / complete）", other))); return 2; }
    }
}

// ---------------- serve：常驻快速模式（字体/库预热，请求目录轮询） ----------------

struct ServeArgs {
    root: String,
    req_dir: String,
    res_dir: String,
    stop_file: String,
    idle_sec: u64,
}

fn parse_serve_args(args: &[String]) -> Result<ServeArgs, String> {
    let mut a = ServeArgs {
        root: String::new(),
        req_dir: String::new(),
        res_dir: String::new(),
        stop_file: String::new(),
        idle_sec: 180,
    };
    let mut i = 0;
    while i < args.len() {
        let k = args[i].as_str();
        if i + 1 >= args.len() {
            return Err(format!("参数 {} 缺少取值", k));
        }
        let v = args[i + 1].clone();
        match k {
            "--root" => a.root = v,
            "--req-dir" => a.req_dir = v,
            "--res-dir" => a.res_dir = v,
            "--stop-file" => a.stop_file = v,
            "--idle-sec" => a.idle_sec = v.parse::<u64>().unwrap_or(180),
            other => return Err(format!("未知参数：{}", other)),
        }
        i += 2;
    }
    if a.root.is_empty() || a.req_dir.is_empty() || a.res_dir.is_empty() {
        return Err("缺少 --root / --req-dir / --res-dir".to_string());
    }
    Ok(a)
}

fn build_serve_fonts(
    root: &Path,
    extra_dirs: &[String],
    embedded: &[Font],
    cache: &mut HashMap<String, Vec<Font>>,
) -> Vec<Font> {
    let mut fonts: Vec<Font> = embedded.to_vec();
    let mut dirs: Vec<PathBuf> = extra_dirs.iter().map(PathBuf::from).collect();
    let rf = root.join("fonts");
    if rf.is_dir() {
        dirs.push(rf);
    }
    if let Some(parent) = root.parent() {
        let shared = parent.join("Fonts");
        if shared.is_dir() {
            dirs.push(shared);
        }
    }
    for d in dirs {
        let key = d.to_string_lossy().to_string();
        if !cache.contains_key(&key) {
            let mut v: Vec<Font> = Vec::new();
            collect_fonts(&d, 0, &mut v);
            cache.insert(key.clone(), v);
        }
        if let Some(v) = cache.get(&key) {
            fonts.extend(v.iter().cloned());
        }
    }
    fonts
}

fn serve_process_request(
    serve: &ServeArgs,
    v: &serde_json::Value,
    embedded: &[Font],
    cache: &mut HashMap<String, Vec<Font>>,
    worlds: &mut HashMap<String, FsWorld>,
    page_store: &mut Option<PageStore>,
) -> (i32, String) {
    let action = v.get("action").and_then(|x| x.as_str()).unwrap_or("");
    let root_s = v.get("root").and_then(|x| x.as_str()).unwrap_or(&serve.root).to_string();
    let main_s = v.get("main").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let overlay = v.get("overlay").and_then(|x| x.as_str()).map(|x| x.to_string());
    let mut extra_dirs: Vec<String> = Vec::new();
    if let Some(arr) = v.get("fontPaths").and_then(|x| x.as_array()) {
        for it in arr {
            if let Some(d) = it.as_str() {
                extra_dirs.push(d.to_string());
            }
        }
    }
    let root_pb = PathBuf::from(&root_s);
    // 持久 World 缓存：按 (root, main, 字体目录集合) 复用，字体册/库只构建一次；
    // 主文件源码与其它文件由 inner 函数按内容/mtime 增量刷新，comemo 增量缓存跨请求命中。
    let root_c = fs::canonicalize(&root_pb).unwrap_or_else(|_| root_pb.clone());
    let main_abs = if Path::new(&main_s).is_absolute() {
        PathBuf::from(&main_s)
    } else {
        root_c.join(&main_s)
    };
    let main_abs = fs::canonicalize(&main_abs).unwrap_or(main_abs);
    let main_id_opt = VirtualPath::virtualize(&root_c, &main_abs).ok()
        .map(|vp| RootedPath::new(VirtualRoot::Project, vp).intern());
    let world_key: Option<String> = if main_id_opt.is_some() {
        let mut fdirs: Vec<String> = extra_dirs.clone();
        let rf = root_c.join("fonts");
        if rf.is_dir() { fdirs.push(rf.to_string_lossy().to_string()); }
        if let Some(parent) = root_c.parent() {
            let shared = parent.join("Fonts");
            if shared.is_dir() { fdirs.push(shared.to_string_lossy().to_string()); }
        }
        fdirs.sort();
        fdirs.dedup();
        Some(format!("{}\u{1}{}\u{1}{}", root_c.to_string_lossy(), main_abs.to_string_lossy(), fdirs.join("\u{2}")))
    } else {
        None
    };
    if let (Some(key), Some(main_id)) = (world_key.as_ref(), main_id_opt) {
        if !worlds.contains_key(key) {
            if worlds.len() >= 4 { worlds.clear(); }
            let fonts = build_serve_fonts(&root_pb, &extra_dirs, embedded, cache);
            let w = FsWorld::new_with_fonts(root_c.clone(), main_id, "", fonts);
            worlds.insert(key.clone(), w);
        }
    }
    let world: Option<&FsWorld> = world_key.as_ref().and_then(|k| worlds.get(k));
    let mut out = String::new();
    match action {
        "compile" => {
            let pdf = v.get("pdf").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let map = v.get("map").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let default_font = v.get("defaultFont").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let default_size = v.get("defaultSize").and_then(|x| x.as_f64());
            let args = CompileArgs {
                root: PathBuf::from(&root_s),
                main: PathBuf::from(&main_s),
                pdf: PathBuf::from(&pdf),
                map: PathBuf::from(&map),
                font_dirs: extra_dirs.iter().map(PathBuf::from).collect(),
                default_font,
                default_size,
            };
            let code = run_compile_inner(&args, &mut out, world, CompileMode::Full, None);
            (code, out)
        }
        "pages" => {
            // 页模式（快速模式）：编译 + map，不写 PDF；页 Frame 留在内存供阅读器按页取图
            let pdf = v.get("pdf").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let map = v.get("map").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let default_font = v.get("defaultFont").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let default_size = v.get("defaultSize").and_then(|x| x.as_f64());
            let args = CompileArgs {
                root: PathBuf::from(&root_s),
                main: PathBuf::from(&main_s),
                pdf: PathBuf::from(&pdf),
                map: PathBuf::from(&map),
                font_dirs: extra_dirs.iter().map(PathBuf::from).collect(),
                default_font,
                default_size,
            };
            let cache_bytes = v.get("cacheBytes").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            let mut snap = PageSnapshot::empty();
            let code = run_compile_inner(&args, &mut out, world, CompileMode::Pages, Some(&mut snap));
            if code == 0 {
                match page_store.as_mut() {
                    Some(st) => {
                        st.set_max_bytes(cache_bytes);
                        st.replace_snapshot(snap);
                    }
                    None => *page_store = Some(PageStore::new(snap, cache_bytes)),
                }
            }
            (code, out)
        }
        "page" => {
            let idx = v.get("page").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            let width = v.get("width").and_then(|x| x.as_u64()).unwrap_or(0).min(4096) as u32;
            let prepared: Option<(u64, typst_layout::Page, f32, f32, Option<Vec<u8>>)> =
                page_store.as_ref().and_then(|st| {
                    if idx >= st.snapshot.pages.len() || width == 0 {
                        return None;
                    }
                    let hash = st.snapshot.hashes[idx];
                    let (w_pt, h_pt) = st.snapshot.sizes[idx];
                    let cached = st.images.get(&(hash, width)).cloned();
                    Some((hash, st.snapshot.pages[idx].clone(), w_pt, h_pt, cached))
                });
            let resp = match prepared {
                None => "{\"ok\":false,\"error\":\"no page snapshot or page out of range\"}".to_string(),
                Some((hash, page, w_pt, h_pt, cached)) => {
                    if let Some(png) = cached {
                        if let Some(st) = page_store.as_mut() {
                            st.touch((hash, width));
                        }
                        let pxh = (width as f32 * h_pt / w_pt.max(0.01)).round().max(1.0) as u32;
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
                        format!(
                            "{{\"ok\":true,\"page\":{},\"width\":{},\"height\":{},\"cached\":true,\"renderMs\":0,\"pngMs\":0,\"png\":\"{}\"}}",
                            idx, width, pxh, b64
                        )
                    } else {
                        let ppp = width as f32 / w_pt.max(0.1);
                        let t_render = Instant::now();
                        let pix = typst_render::render(
                            &page,
                            &typst_render::RenderOptions {
                                pixel_per_pt: typst::utils::Scalar::new(ppp as f64),
                                render_bleed: false,
                            },
                        );
                        let render_ms = t_render.elapsed().as_millis() as u64;
                        let pw = pix.width();
                        let ph = pix.height();
                        let t_png = Instant::now();
                        match encode_page_png(&pix) {
                            Ok(png) => {
                                let png_ms = t_png.elapsed().as_millis() as u64;
                                let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
                                let len = png.len();
                                if let Some(st) = page_store.as_mut() {
                                    st.images.insert((hash, width), png);
                                    st.touch((hash, width));
                                    st.bytes += len;
                                    st.trim();
                                }
                                format!(
                                    "{{\"ok\":true,\"page\":{},\"width\":{},\"height\":{},\"cached\":false,\"renderMs\":{},\"pngMs\":{},\"png\":\"{}\"}}",
                                    idx, pw, ph, render_ms, png_ms, b64
                                )
                            }
                            Err(e) => format!(
                                "{{\"ok\":false,\"error\":\"PNG 编码失败：{}\"}}",
                                json_escape(&e.to_string())
                            ),
                        }
                    }
                }
            };
            (0, resp)
        }
        "pages_clear" => {
            *page_store = None;
            (0, "{\"ok\":true}".to_string())
        }
        "page_cache_limit" => {
            let bytes = v.get("bytes").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            if bytes > 0 {
                if let Some(st) = page_store.as_mut() {
                    st.set_max_bytes(bytes);
                }
            }
            (0, "{\"ok\":true}".to_string())
        }
        "check" | "complete" => {
            let ide = IdeArgs {
                action: action.to_string(),
                root: root_s,
                main: main_s,
                pos: v.get("pos").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                explicit: v.get("explicit").and_then(|x| x.as_bool()).unwrap_or(false),
                overlay,
                font_dirs: extra_dirs,
            };
            let code = run_ide_inner(&ide, &mut out, world);
            (code, out)
        }
        other => (
            2,
            ide_fail(&format!("serve 不支持的 action：{}", other)),
        ),
    }
}

/// serve 同批请求的处理优先级：编译主链路 > 取页 > 检查/补齐
fn req_priority(v: &serde_json::Value) -> u8 {
    match v.get("action").and_then(|x| x.as_str()).unwrap_or("") {
        "pages" | "compile" | "pages_clear" => 0,
        "page" | "page_cache_limit" => 1,
        _ => 2,
    }
}

fn run_serve(args: &ServeArgs) -> i32 {
    let req_dir = PathBuf::from(&args.req_dir);
    let res_dir = PathBuf::from(&args.res_dir);
    let _ = fs::create_dir_all(&req_dir);
    let _ = fs::create_dir_all(&res_dir);
    let mut embedded: Vec<Font> = Vec::new();
    for data in typst_assets::fonts() {
        let bytes = Bytes::new(data.to_vec());
        for f in Font::iter(bytes) {
            embedded.push(f);
        }
    }
    let mut cache: HashMap<String, Vec<Font>> = HashMap::new();
    let mut worlds: HashMap<String, FsWorld> = HashMap::new();
    let mut page_store: Option<PageStore> = None;
    let t_start = Instant::now();
    let mut last_activity = Instant::now();
    let mut handled = 0usize;
    // 启动标记文件：让应用知道 daemon 已就绪
    let ready = res_dir.parent().map(|p| p.join("ready")).unwrap_or_else(|| res_dir.join("ready"));
    let _ = fs::write(&ready, format!("{}", std::process::id()));
    loop {
        if !args.stop_file.is_empty() && Path::new(&args.stop_file).exists() {
            break;
        }
        let idle_secs = last_activity.elapsed().as_secs();
        if args.idle_sec > 0 && idle_secs > args.idle_sec {
            break;
        }
        // 空闲越久轮询频率越低：每分钟减半（20ms → 40 → 80 → 160 → 320ms 封顶）
        let slow = (idle_secs / 60).min(4) as u32;
        let poll_ms = 20u64 << slow;
        let mut names: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = fs::read_dir(&req_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("json") {
                    names.push(p);
                }
            }
        }
        names.sort();
        // 同批请求按优先级处理：编译/页分发（pages/compile/pages_clear）> 取页（page）> 检查/补齐（check/complete）。
        // serve 单线程顺序执行，若不排序，先到的 check（整篇 typst::compile）会把随后到达的编译请求压在队列里。
        let mut jobs: Vec<(u8, String, String)> = Vec::with_capacity(names.len());
        for req_path in names {
            let id = req_path.file_stem().and_then(|x| x.to_str()).unwrap_or("0").to_string();
            let text = fs::read_to_string(&req_path).unwrap_or_default();
            let _ = fs::remove_file(&req_path);
            let prio = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .map(|v| req_priority(&v))
                .unwrap_or(2);
            jobs.push((prio, id, text));
        }
        jobs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for (_prio, id, text) in jobs {
            let resp = match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(v) => {
                    let (code, out) = serve_process_request(args, &v, &embedded, &mut cache, &mut worlds, &mut page_store);
                    format!("{{\"exit\":{},\"out\":\"{}\"}}", code, json_escape(&out))
                }
                Err(e) => format!(
                    "{{\"exit\":2,\"out\":\"{}\"}}",
                    json_escape(&ide_fail(&format!("请求 JSON 解析失败：{}", e)))
                ),
            };
            let res_path = res_dir.join(format!("{}.json", id));
            let _ = atomic_write(&res_path, resp.as_bytes());
            // 写请求处理计数/统计
            let stats = res_dir.parent().map(|p| p.join("stats")).unwrap_or_else(|| res_dir.join("stats"));
            let _ = fs::write(
                &stats,
                format!(
                    "{{\"handled\":{},\"uptimeMs\":{},\"fontsEmbedded\":{},\"cachedDirs\":{}}}",
                    handled + 1,
                    t_start.elapsed().as_millis(),
                    embedded.len(),
                    cache.len()
                ),
            );
            handled += 1;
            last_activity = Instant::now();
        }
        std::thread::sleep(std::time::Duration::from_millis(poll_ms));
    }
    let _ = fs::remove_file(&ready);
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "version" | "--version" => {
            println!(
                "{{\"name\":\"typst-sync-helper\",\"version\":\"{}\",\"typst\":\"{}\",\"map\":\"v2\",\"ide\":true,\"serve\":true}}",
                env!("CARGO_PKG_VERSION"),
                "0.15.1"
            );
        }
        "serve" => match parse_serve_args(&args[1..]) {
            Ok(a) => {
                let code = run_serve(&a);
                std::process::exit(code);
            }
            Err(e) => {
                println!("{}", ide_fail(&format!("参数错误：{}", e)));
                std::process::exit(2);
            }
        },
        "ide" => match parse_ide_args(&args[1..]) {
            Ok(a) => {
                let code = run_ide(&a);
                std::process::exit(code);
            }
            Err(e) => {
                println!("{}", ide_fail(&format!("参数错误：{}", e)));
                std::process::exit(2);
            }
        },
        "compile" => match parse_args(&args[1..]) {
            Ok(a) => {
                let code = run_compile(&a);
                std::process::exit(code);
            }
            Err(e) => {
                println!(
                    "{{\"ok\":false,\"durationMs\":0,\"diagnostics\":[{{\"severity\":\"error\",\"file\":\"\",\"line\":0,\"col\":0,\"message\":\"参数错误：{}\"}}]}}",
                    json_escape(&e)
                );
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("typst-sync-helper {}", env!("CARGO_PKG_VERSION"));
            eprintln!("usage:");
            eprintln!("  typst-sync-helper compile --root R --main M --pdf P [--map U] [--font-path F]... [--default-font F] [--default-size N]");
            eprintln!("  typst-sync-helper ide --action check|complete --root R --main M [--pos N] [--explicit 1] [--overlay O]");
            eprintln!("  typst-sync-helper serve --root R --req-dir D --res-dir D2 [--stop-file F] [--idle-sec N]");
            eprintln!("  typst-sync-helper version");
            std::process::exit(2);
        }
    }
}
