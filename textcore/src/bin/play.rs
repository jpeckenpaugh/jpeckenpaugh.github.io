use std::io::{self, BufRead, Write};
use textcore::{parse_input, Game, Input, Output};

mod art_sidecar {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    #[derive(Clone, Debug)]
    pub struct Art {
        pub label: String,
        pub lines: Vec<String>,
    }

    #[derive(Clone, Debug)]
    pub struct Sidecar {
        pub arts: BTreeMap<String, Art>,
        pub hooks: BTreeMap<String, Hook>,
    }

    #[derive(Clone, Debug)]
    pub struct Hook {
        pub kind: String,
        pub art: Option<String>,
        pub arts: Vec<String>,
        pub repeat: usize,
    }

    // --- minimal JSON parser (just enough for the sidecar schema) ---
    #[derive(Clone, Debug)]
    enum J {
        Null,
        #[allow(dead_code)]
        Bool(bool),
        Str(String),
        Arr(Vec<J>),
        Obj(Vec<(String, J)>),
        #[allow(dead_code)]
        Num(String),
    }

    struct P<'a> {
        b: &'a [u8],
        i: usize,
    }
    impl<'a> P<'a> {
        fn new(s: &'a str) -> Self { Self { b: s.as_bytes(), i: 0 } }
        fn skip(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') { self.i += 1; } }
        fn peek(&mut self) -> Option<u8> { self.skip(); self.b.get(self.i).copied() }
        fn parse_val(&mut self) -> Option<J> {
            match self.peek()? {
                b'"' => self.parse_str().map(J::Str),
                b'{' => self.parse_obj(),
                b'[' => self.parse_arr(),
                b't' => { self.consume_lit("true")?; Some(J::Bool(true)) }
                b'f' => { self.consume_lit("false")?; Some(J::Bool(false)) }
                b'n' => { self.consume_lit("null")?; Some(J::Null) }
                b'-' | b'0'..=b'9' => self.parse_num(),
                _ => None,
            }
        }
        fn consume_lit(&mut self, lit: &str) -> Option<()> {
            self.skip();
            if self.b[self.i..].starts_with(lit.as_bytes()) { self.i += lit.len(); Some(()) } else { None }
        }
        fn parse_str(&mut self) -> Option<String> {
            self.skip();
            if self.b.get(self.i).copied()? != b'"' { return None; }
            self.i += 1;
            let mut out = String::new();
            while self.i < self.b.len() {
                let c = self.b[self.i];
                self.i += 1;
                match c {
                    b'"' => return Some(out),
                    b'\\' => {
                        let e = *self.b.get(self.i)?; self.i += 1;
                        match e {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => {
                                // minimal unicode escape handling
                                if self.i + 4 > self.b.len() { return None; }
                                let hex = std::str::from_utf8(&self.b[self.i..self.i+4]).ok()?;
                                let code = u32::from_str_radix(hex, 16).ok()?;
                                if let Some(ch) = char::from_u32(code) { out.push(ch); }
                                self.i += 4;
                            }
                            other => out.push(other as char),
                        }
                    }
                    _ => {
                        // utf-8 passthrough
                        if c < 128 { out.push(c as char); }
                        else {
                            // decode utf-8 char
                            let start = self.i - 1;
                            let mut end = self.i;
                            while end < self.b.len() && (self.b[end] & 0b1100_0000) == 0b1000_0000 { end += 1; }
                            if let Ok(s) = std::str::from_utf8(&self.b[start..end]) { out.push_str(s); }
                            self.i = end;
                        }
                    }
                }
            }
            None
        }
        fn parse_num(&mut self) -> Option<J> {
            self.skip();
            let start = self.i;
            if self.b.get(self.i) == Some(&b'-') { self.i += 1; }
            while self.i < self.b.len() && self.b[self.i].is_ascii_digit() { self.i += 1; }
            if self.i < self.b.len() && self.b[self.i] == b'.' { self.i += 1; while self.i < self.b.len() && self.b[self.i].is_ascii_digit() { self.i += 1; } }
            if self.i < self.b.len() && (self.b[self.i] == b'e' || self.b[self.i] == b'E') {
                self.i += 1; if self.i < self.b.len() && (self.b[self.i] == b'+' || self.b[self.i] == b'-') { self.i += 1; }
                while self.i < self.b.len() && self.b[self.i].is_ascii_digit() { self.i += 1; }
            }
            Some(J::Num(String::from_utf8_lossy(&self.b[start..self.i]).to_string()))
        }
        fn parse_arr(&mut self) -> Option<J> {
            self.skip(); if *self.b.get(self.i)? != b'[' { return None; } self.i += 1;
            let mut items = Vec::new();
            loop {
                self.skip();
                if *self.b.get(self.i)? == b']' { self.i += 1; break; }
                items.push(self.parse_val()?);
                self.skip();
                if *self.b.get(self.i)? == b',' { self.i += 1; continue; }
                if *self.b.get(self.i)? == b']' { self.i += 1; break; }
                return None;
            }
            Some(J::Arr(items))
        }
        fn parse_obj(&mut self) -> Option<J> {
            self.skip(); if *self.b.get(self.i)? != b'{' { return None; } self.i += 1;
            let mut items: Vec<(String, J)> = Vec::new();
            loop {
                self.skip();
                if *self.b.get(self.i)? == b'}' { self.i += 1; break; }
                let k = self.parse_str()?;
                self.skip();
                if *self.b.get(self.i)? != b':' { return None; } self.i += 1;
                let v = self.parse_val()?;
                items.push((k, v));
                self.skip();
                if *self.b.get(self.i)? == b',' { self.i += 1; continue; }
                if *self.b.get(self.i)? == b'}' { self.i += 1; break; }
                return None;
            }
            Some(J::Obj(items))
        }
    }

    fn obj_get<'a>(obj: &'a [(String, J)], key: &str) -> Option<&'a J> {
        obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    fn as_str(v: &J) -> Option<&str> { if let J::Str(s) = v { Some(s) } else { None } }
    fn as_arr(v: &J) -> Option<&Vec<J>> { if let J::Arr(a) = v { Some(a) } else { None } }
    fn as_obj(v: &J) -> Option<&Vec<(String, J)>> { if let J::Obj(o) = v { Some(o) } else { None } }

    fn parse_sidecar(src: &str) -> Option<Sidecar> {
        let mut p = P::new(src);
        let root = p.parse_val()?;
        let root = as_obj(&root)?;
        let arts_v = obj_get(root, "arts")?;
        let arts_obj = as_obj(arts_v)?;
        let mut arts: BTreeMap<String, Art> = BTreeMap::new();
        for (id, av) in arts_obj {
            if let Some(ao) = as_obj(av) {
                let label = obj_get(ao, "label").and_then(as_str).unwrap_or(id).to_string();
                let mut lines: Vec<String> = Vec::new();
                if let Some(ls) = obj_get(ao, "lines").and_then(as_arr) {
                    for l in ls { if let Some(s) = as_str(l) { lines.push(s.to_string()); } }
                }
                arts.insert(id.clone(), Art { label, lines });
            }
        }
        let mut hooks: BTreeMap<String, Hook> = BTreeMap::new();
        if let Some(hooks_v) = obj_get(root, "hooks").and_then(as_obj) {
            for (hk, hv) in hooks_v {
                if let Some(ho) = as_obj(hv) {
                    let kind = obj_get(ho, "kind").and_then(as_str).unwrap_or("").to_string();
                    let art = obj_get(ho, "art").and_then(as_str).map(|s| s.to_string());
                    let mut arts_list: Vec<String> = Vec::new();
                    if let Some(a) = obj_get(ho, "arts").and_then(as_arr) {
                        for item in a { if let Some(s) = as_str(item) { arts_list.push(s.to_string()); } }
                    }
                    let repeat = obj_get(ho, "repeat")
                        .and_then(|v| if let J::Num(n) = v { n.parse::<usize>().ok() } else { None })
                        .unwrap_or(1)
                        .max(1);
                    hooks.insert(hk.clone(), Hook { kind, art, arts: arts_list, repeat });
                }
            }
        }
        Some(Sidecar { arts, hooks })
    }

    pub fn load_from_path(path: &Path) -> Option<Sidecar> {
        let src = fs::read_to_string(path).ok()?;
        parse_sidecar(&src)
    }

    pub fn embedded() -> Option<Sidecar> {
        // Compile-time embedded fallback (keeps dev builds working even without file lookup).
        let src = include_str!("../../art/sidecar.json");
        parse_sidecar(src)
    }

    pub fn resolve_path(explicit: Option<&str>) -> Option<PathBuf> {
        if let Some(p) = explicit {
            let pb = PathBuf::from(p);
            if pb.is_file() { return Some(pb); }
            return None;
        }
        if let Ok(p) = std::env::var("TEXTCORE_ART") {
            let pb = PathBuf::from(p);
            if pb.is_file() { return Some(pb); }
        }
        let mut candidates: Vec<PathBuf> = Vec::new();
        // cwd-relative
        candidates.push(PathBuf::from("textcore/art/sidecar.json"));
        candidates.push(PathBuf::from("art/sidecar.json"));
        // exe-relative
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("art/sidecar.json"));
                candidates.push(dir.join("../art/sidecar.json"));
                candidates.push(dir.join("../../art/sidecar.json"));
                candidates.push(dir.join("../../../art/sidecar.json"));
                candidates.push(dir.join("../../textcore/art/sidecar.json"));
                candidates.push(dir.join("../../../textcore/art/sidecar.json"));
            }
        }
        // compile-time source location
        candidates.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/art/sidecar.json")));
        for c in candidates {
            if c.is_file() { return Some(c); }
        }
        None
    }

    pub fn load_auto(explicit: Option<&str>) -> Option<Sidecar> {
        if let Some(p) = resolve_path(explicit) {
            if let Some(sc) = load_from_path(&p) {
                return Some(sc);
            }
        }
        // fallback to embedded
        embedded()
    }

    fn pad_to_width(s: &str, width: usize) -> String {
        let mut out = s.to_string();
        let len = s.chars().count();
        if len < width { for _ in 0..(width - len) { out.push(' '); } }
        out
    }

    fn render_logo(art: &Art) -> String {
        let mut out = String::new();
        for line in &art.lines {
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    fn render_players_side_by_side(left: &Art, right: &Art) -> String {
        let left_w = left.lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);

        let gap = "   ";
        let rows = left.lines.len().max(right.lines.len());

        let mut out = String::new();
        // labels
        let left_label = format!("[{}]", left.label);
        let right_label = format!("[{}]", right.label);
        out.push_str(&pad_to_width(&left_label, left_w));
        out.push_str(gap);
        out.push_str(&right_label);
        out.push_str("\n");

        for i in 0..rows {
            let l = left.lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let r = right.lines.get(i).map(|s| s.as_str()).unwrap_or("");
            out.push_str(&pad_to_width(l, left_w));
            out.push_str(gap);
            out.push_str(r);
            out.push_str("\n");
        }
        out
    }

    fn render_single(art: &Art) -> String {
        let mut out = String::new();
        let label = format!("[{}]", art.label);
        out.push_str(&label);
        out.push('\n');
        for line in &art.lines {
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    fn render_repeated(art: &Art, count: usize) -> String {
        let count = count.max(1);
        let width = art.lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let gap = "  ";
        let rows = art.lines.len();
        let mut out = String::new();
        // labels
        let label = format!("[{}]", art.label);
        let mut labels: Vec<String> = Vec::new();
        for _ in 0..count { labels.push(pad_to_width(&label, width)); }
        out.push_str(&labels.join(gap));
        out.push('\n');
        for i in 0..rows {
            let mut cols: Vec<String> = Vec::new();
            for _ in 0..count {
                let l = art.lines.get(i).map(|s| s.as_str()).unwrap_or("");
                cols.push(pad_to_width(l, width));
            }
            out.push_str(&cols.join(gap));
            out.push('\n');
        }
        out
    }

    pub fn render_for_screen(sc: &Sidecar, screen: &str, text_hint: &str) -> Option<String> {
        let key = format!("screen:{}", screen);
        let hook = sc.hooks.get(&key)?;
        match hook.kind.as_str() {
            "logo" => {
                let art_id = hook.art.as_ref()?;
                let art = sc.arts.get(art_id)?;
                Some(render_logo(art))
            }
            "players" => {
                let left = sc.arts.get(hook.arts.get(0)?)?;
                let right = sc.arts.get(hook.arts.get(1)?)?;
                Some(render_players_side_by_side(left, right))
            }
            "single" => {
                let art_id = hook.art.as_ref()?;
                let art = sc.arts.get(art_id)?;
                if hook.repeat > 1 {
                    Some(render_repeated(art, hook.repeat))
                } else {
                    Some(render_single(art))
                }
            }
            "battle" => {
                // Pick hawk for hawk/boss stage, otherwise crow.
                let is_hawk = text_hint.contains("Hawk");
                let art_id = if is_hawk {
                    hook.arts.get(1).or(hook.art.as_ref()).map(|s| s.as_str())
                } else {
                    hook.art.as_ref().or(hook.arts.get(0)).map(|s| s.as_str())
                }?;
                let art = sc.arts.get(art_id)?;
                if is_hawk {
                    Some(render_single(art))
                } else {
                    // Count crow enemies from battle text lines like "- Baby Crow (HP ...)"
                    let count = text_hint.lines().filter(|l| {
                        let t = l.trim_start();
                        t.starts_with("- Baby Crow") || t.starts_with("- Crow")
                    }).count();
                    let n = if count == 0 { 1 } else { count };
                    Some(render_repeated(art, n))
                }
            }
            _ => None,
        }
    }
}

fn print_jsonl_help() {
    eprintln!("textcore-play (std host)");
    eprintln!("Inputs (stdin, one per line):");
    eprintln!("  JSONL: {{\"cmd\":\"start\",\"seed\":42}}");
    eprintln!("         {{\"cmd\":\"key\",\"key\":\"down\"}}  {{\"cmd\":\"key\",\"key\":\"enter\"}}  {{\"cmd\":\"key\",\"key\":\"s\"}}");
    eprintln!("         {{\"cmd\":\"text\",\"text\":\"Arin\"}}  (for name input)");
    eprintln!("  Text:  start 42 | up | down | left | right | enter | a | s | back | esc | Arin");
    eprintln!("  Commands: help | quit");
    eprintln!("Output: JSONL view/event per step (includes action manifest).");
    eprintln!();
}

fn print_human_help() {
    println!("textcore-play (human mode)");
    println!("Commands: 1-9 pick an action, or type: up/down/left/right/enter/a/s/back/esc/start <seed>/help/quit");
    println!("Name input: type a name and press Enter. (Use --jsonl for machine JSONL mode.)");
    println!();
}

fn is_name_input_context(out: &Output) -> bool {
    out.state.phase == "name_input" || out.screen == "name_input"
}

fn render_human(out: &Output, art: Option<&art_sidecar::Sidecar>) -> String {
    let mut s = String::new();
    // Clear screen for human mode so each step renders as a fresh screen.
    s.push_str("\x1B[2J\x1B[H");
    // Presentation-only ASCII art (host sidecar). Never used in --jsonl mode.
    if let Some(sc) = art {
        if let Some(block) = art_sidecar::render_for_screen(sc, &out.screen, &out.text) {
            s.push_str("\n");
            s.push_str(&block);
        }
    }
    s.push_str("========================================\n");
    s.push_str(&format!("{} | phase: {} | {} HP {}/{} MP {}/{} Gold {}\n",
        out.title,
        out.state.phase,
        out.state.player_name,
        out.state.hp, out.state.max_hp,
        out.state.mp, out.state.max_mp,
        out.state.gold,
    ));
    s.push_str("========================================\n");
    if out.screen == "dialog" {
        s.push_str(&format!("[{}]\n", out.title));
    }
    if !out.text.is_empty() {
        s.push_str(&out.text);
        if !out.text.ends_with('\n') { s.push('\n'); }
    }
    if !out.log.is_empty() {
        s.push_str("\n-- Log --\n");
        // show last few log lines to keep it readable
        let start = if out.log.len() > 6 { out.log.len() - 6 } else { 0 };
        for line in &out.log[start..] {
            s.push_str("- ");
            s.push_str(line);
            s.push('\n');
        }
    }
    if !out.actions.is_empty() {
        s.push_str("\nActions:\n");
        for (i, a) in out.actions.iter().enumerate() {
            let n = i + 1;
            let keys = if a.keys.is_empty() { String::new() } else { format!(" [{}]", a.keys.join("/")) };
            s.push_str(&format!("  {}) {}{} - {}\n", n, a.id, keys, a.desc));
        }
    }
    s.push_str("\n> ");
    s
}

fn action_to_input(action_id: &str, keys: &[String]) -> Option<Input> {
    // Prefer semantic key mapping when present.
    for k in keys {
        let lk = k.to_ascii_lowercase();
        match lk.as_str() {
            "enter" | "a" | "up" | "down" | "left" | "right" | "s" | "back" | "esc" | "escape" | "backspace" => {
                let mapped = match lk.as_str() {
                    "back" => "s".to_string(),
                    "escape" => "esc".to_string(),
                    other => other.to_string(),
                };
                return Some(Input::Key(mapped));
            }
            _ => {}
        }
    }
    // Use the primary manifest key if it's a direct-select token (number, etc.).
    if let Some(k) = keys.first() {
        let lk = k.to_ascii_lowercase();
        if !lk.is_empty() && !lk.starts_with('<') && !lk.contains(' ') {
            return Some(Input::Key(lk));
        }
    }
    // Fallbacks by id
    match action_id {
        "confirm" => Some(Input::Key("enter".to_string())),
        "back" => Some(Input::Key("s".to_string())),
        _ => Some(Input::Action(action_id.to_string())),
    }
}

fn parse_number_selection(trimmed: &str) -> Option<usize> {
    if trimmed.is_empty() || trimmed.len() > 2 { return None; }
    if !trimmed.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let n: usize = trimmed.parse().ok()?;
    if n >= 1 { Some(n) } else { None }
}

fn map_human_line(line: &str, out: &Output) -> Option<Input> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    let name_ctx = is_name_input_context(out);
    if trimmed.is_empty() {
        // Direct-selection convenience: empty Enter confirms/default action when available.
        if !name_ctx {
            if let Some(a) = out.actions.first() {
                if let Some(inp) = action_to_input(&a.id, &a.keys) {
                    return Some(inp);
                }
            }
        }
        return None;
    }

    // number selection (works in all contexts, including name input)
    if let Some(n) = parse_number_selection(&lower) {
        let idx = n - 1;
        if idx < out.actions.len() {
            let a = &out.actions[idx];
            // Special cases
            if a.id == "text" {
                // prompt user; no state change
                println!("Type the name as a line, then press Enter to confirm.");
                print!("\n> ");
                io::stdout().flush().ok();
                return None;
            }
            if a.id == "start_seed" {
                println!("Type: start <seed>   (example: start 42)");
                print!("\n> ");
                io::stdout().flush().ok();
                return None;
            }
            if let Some(inp) = action_to_input(&a.id, &a.keys) {
                return Some(inp);
            }
        }
        // out of range number falls through (may be treated as text in name ctx)
        if !name_ctx {
            println!("No action {}. Pick a listed number or type a command.", n);
            print!("\n> ");
            io::stdout().flush().ok();
            return None;
        }
        // in name ctx, an out-of-range number could be part of a name; fall through to text
    }

    if name_ctx {
        // In name input: only explicit commands are enter/back/esc/backspace/help/quit/start.
        // Do NOT treat 'a' or 's' as commands (they are valid name letters).
        match lower.as_str() {
            "enter" => return Some(Input::Key("enter".to_string())),
            "back" | "esc" | "escape" => return Some(Input::Key("esc".to_string())),
            "backspace" => return Some(Input::Key("backspace".to_string())),
            _ => {}
        }
        if lower.starts_with("start ") || lower == "start" {
            return Some(parse_input(trimmed));
        }
        // Anything else is the name text.
        return Some(Input::Text(trimmed.to_string()));
    }

    // Normal (non-name-input) context
    // direct commands
    match lower.as_str() {
        "up" | "down" | "left" | "right" | "enter" | "a" | "s" | "b" | "back" | "esc" | "escape" | "confirm" | "backspace" => {
            let key = match lower.as_str() {
                "confirm" => "enter",
                "back" | "b" => "s",
                "escape" => "esc",
                x => x,
            };
            return Some(Input::Key(key.to_string()));
        }
        _ => {}
    }
    if lower.starts_with("start ") || lower == "start" {
        return Some(parse_input(trimmed));
    }

    // Fall back to the core parser for anything else (including JSONL lines typed manually).
    Some(parse_input(trimmed))
}

fn run_jsonl() {
    let mut game = Game::new(42);
    print_jsonl_help();
    let out = game.start_output();
    println!("{}", out.to_json_line());
    io::stdout().flush().ok();

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let lower = trimmed.to_ascii_lowercase();
        if lower == "quit" || lower == "exit" || lower == ":q" {
            eprintln!("bye");
            break;
        }
        if lower == "help" || lower == "?" {
            print_jsonl_help();
            continue;
        }
        let input = parse_input(trimmed);
        let out = game.step(input);
        println!("{}", out.to_json_line());
        io::stdout().flush().ok();
    }
}

fn run_human(art: Option<art_sidecar::Sidecar>) {
    let mut game = Game::new(42);
    print_human_help();
    if let Some(ref sc) = art {
        let n = sc.arts.len();
        println!("(ASCII art: ON, {} art(s) loaded from sidecar)  Use --no-art to disable.", n);
        println!();
    } else {
        println!("(ASCII art: OFF)  Use --art to auto-load sidecar.");
        println!();
    }
    let mut out = game.start_output();
    print!("{}", render_human(&out, art.as_ref()));
    io::stdout().flush().ok();

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        // Empty Enter defaults to first action (or confirm in name-input context),
        // so the player can advance/confirm without typing "1".
        let effective: String = if trimmed.is_empty() {
            if is_name_input_context(&out) { "enter".to_string() } else { "1".to_string() }
        } else {
            trimmed.to_string()
        };
        let lower = effective.to_ascii_lowercase();
        if lower == "quit" || lower == "exit" || lower == ":q" {
            println!("bye");
            break;
        }
        if lower == "help" || lower == "?" {
            print_human_help();
            print!("{}", render_human(&out, art.as_ref()));
            io::stdout().flush().ok();
            continue;
        }

        let Some(input) = map_human_line(&effective, &out) else {
            continue;
        };

        out = game.step(input);

        print!("\n{}", render_human(&out, art.as_ref()));
        io::stdout().flush().ok();
    }
}

#[derive(Clone, Debug)]
struct CliOpts {
    jsonl: bool,
    art: Option<bool>, // None = auto
    art_path: Option<String>,
}

fn parse_cli_args() -> CliOpts {
    let args: Vec<String> = std::env::args().collect();
    let mut opts = CliOpts { jsonl: false, art: None, art_path: None };
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--jsonl" => { opts.jsonl = true; }
            "--art" => { opts.art = Some(true); }
            "--no-art" => { opts.art = Some(false); }
            "--art-path" => {
                if i + 1 < args.len() { opts.art_path = Some(args[i + 1].clone()); i += 1; opts.art = Some(true); }
            }
            _ => {}
        }
        i += 1;
    }
    opts
}

fn main() {
    let opts = parse_cli_args();
    if opts.jsonl {
        // Machine-clean: no art/ANSI sidecar rendering.
        run_jsonl();
    } else {
        let art = match opts.art {
            Some(false) => None,
            Some(true) => art_sidecar::load_auto(opts.art_path.as_deref()),
            None => {
                // Auto-enable when sidecar is found (embedded fallback makes this on by default).
                art_sidecar::load_auto(opts.art_path.as_deref())
            }
        };
        run_human(art);
    }
}
