//! Syntax highlighting with syntect, a line at a time and kept between
//! edits (ADR-0027), from Text Editor: an edit recolours from its line on, only until the
//! parser's state meets what it was before, and a frame does a few
//! milliseconds of that at most, so a long file never stalls typing. Lines
//! not reached yet keep their old colours.

use std::ops::Range;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use egui::{Color32, FontId, Stroke};
use syntect::highlighting::{
    FontStyle, HighlightState, Highlighter as Styler, RangedHighlightIterator, Theme,
};
use syntect::parsing::{
    ParseState, ScopeStack, SyntaxDefinition, SyntaxReference, SyntaxSet, SyntaxSetBuilder,
};

/// Files larger than this are shown plain: laying them out costs enough.
pub const MOST_BYTES: usize = 4 << 20;
/// Lines longer than this (minified files) are shown plain, and the parser
/// passes over them as it found them.
const LONGEST_LINE: usize = 20_000;

/// The syntaxes, loaded once: bat's set, which is syntect's own and more
/// (TOML, TypeScript, Dockerfile...).
pub fn syntaxes() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(two_face::syntax::extra_newlines)
}

/// Our Containerfile syntax, in a set of its own: adding it to bat's would
/// link all of that again, a few hundred milliseconds where this takes few.
fn containerfiles() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(|| {
        let mut set = SyntaxSetBuilder::new();
        set.add(
            SyntaxDefinition::load_from_str(
                include_str!("highlight/containerfile.sublime-syntax"),
                true,
                None,
            )
            .expect("the Containerfile syntax parses"),
        );
        set.build()
    })
}

/// A syntax by name, and the set it belongs to.
fn find(name: &str) -> Option<(&'static SyntaxSet, &'static SyntaxReference)> {
    let set = if name == CONTAINERFILE {
        containerfiles()
    } else {
        syntaxes()
    };
    set.find_syntax_by_name(name).map(|syntax| (set, syntax))
}

/// The themes, egui_extras' defaults: base16-mocha in dark, Solarized in
/// light. Text in the theme's own foreground is drawn in the skin's text
/// colour instead.
fn theme(dark: bool) -> &'static Theme {
    static THEMES: OnceLock<syntect::highlighting::ThemeSet> = OnceLock::new();
    let set = THEMES.get_or_init(syntect::highlighting::ThemeSet::load_defaults);
    &set.themes[if dark {
        "base16-mocha.dark"
    } else {
        "Solarized (light)"
    }]
}

/// Our syntax for Containerfiles and Dockerfiles, in place of bat's.
const CONTAINERFILE: &str = "Containerfile";

/// A Containerfile or Dockerfile by its name: `Containerfile`,
/// `Dockerfile.dev`, `app.containerfile`, `Containerfile.prod`.
fn is_containerfile(file: &str) -> bool {
    let file = file.to_lowercase();
    ["containerfile", "dockerfile"].iter().any(|base| {
        file == *base
            || file
                .strip_prefix(base)
                .is_some_and(|rest| rest.starts_with('.'))
            || file
                .strip_suffix(base)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// The syntax for a file: by its name, else its first line (`#!/bin/sh`).
pub fn detect(name: Option<&str>, text: &str) -> Option<String> {
    let set = syntaxes();
    let file = name.and_then(|n| std::path::Path::new(n).file_name()?.to_str());
    if file.is_some_and(is_containerfile) {
        return Some(CONTAINERFILE.to_string());
    }
    let by_name = name.and_then(|name| {
        let path = std::path::Path::new(name);
        let ext = path.extension().and_then(|e| e.to_str());
        let file = path.file_name().and_then(|f| f.to_str());
        ext.and_then(|e| set.find_syntax_by_extension(e))
            .or_else(|| file.and_then(|f| set.find_syntax_by_extension(f)))
    });
    let first = text.lines().next().unwrap_or("");
    by_name
        .or_else(|| set.find_syntax_by_first_line(first))
        .filter(|s| !is_plain(s))
        .map(|s| {
            if s.name == "Dockerfile" {
                CONTAINERFILE
            } else {
                &s.name
            }
        })
        .map(str::to_string)
}

/// The language a code fence's tag or a file extension names (`rust`,
/// `rs`, `toml`, `Dockerfile`), if it's one with colours.
pub fn language_for(tag: &str) -> Option<String> {
    let token = match tag.to_lowercase().as_str() {
        "" => return None,
        "rust" => "rs".to_string(),
        "python" => "py".to_string(),
        "javascript" => "js".to_string(),
        "typescript" => "ts".to_string(),
        "bash" | "shell" | "zsh" => "sh".to_string(),
        "markdown" => "md".to_string(),
        "yml" => "yaml".to_string(),
        "c++" => "cpp".to_string(),
        "dockerfile" | "containerfile" | "docker" => return Some(CONTAINERFILE.to_string()),
        "golang" => "go".to_string(),
        other => other.to_string(),
    };
    syntaxes()
        .find_syntax_by_token(&token)
        .filter(|s| !is_plain(s))
        .map(|s| s.name.clone())
}

/// A whole text highlighted, for a code block or a file shown to read: its
/// highlighter is kept in egui's memory under `id`, so later frames recolour
/// only what changed, and another frame is asked for while colouring goes on.
pub fn layout_job(
    ui: &egui::Ui,
    id: egui::Id,
    text: &str,
    language: Option<&str>,
    font: &FontId,
) -> LayoutJob {
    #[derive(Clone)]
    struct Kept {
        highlighter: Highlighter,
        /// The last job, and what it was made from.
        job: Option<((u64, u32, Color32, bool), LayoutJob)>,
    }
    let (dark, plain) = (ui.visuals().dark_mode, ui.visuals().text_color());
    // A monochrome skin's code is all in the text colour.
    let colours = !crate::skin::monochrome(ui.ctx());
    let language = language.map(str::to_string);
    let (job, pending) = ui.ctx().data_mut(|d| {
        let kept = d.get_temp_mut_or_insert_with(id.with("highlight"), || Kept {
            highlighter: Highlighter::new(language.clone(), dark),
            job: None,
        });
        let h = &mut kept.highlighter;
        h.set(language, dark);
        h.update(text);
        h.advance(Duration::from_millis(4));
        let key = (h.generation(), font.size.to_bits(), plain, colours);
        let job = match &kept.job {
            Some((k, job)) if *k == key => job.clone(),
            _ => {
                let job = h.job_coloured(font, plain, colours);
                kept.job = Some((key, job.clone()));
                job
            }
        };
        (job, kept.highlighter.pending())
    });
    if pending {
        ui.ctx().request_repaint();
    }
    job
}

fn is_plain(syntax: &SyntaxReference) -> bool {
    syntax.name == "Plain Text"
}

/// The languages to choose from, by name, Plain Text left out.
pub fn languages() -> Vec<&'static str> {
    let mut names: Vec<&str> = syntaxes()
        .syntaxes()
        .iter()
        .filter(|s| !is_plain(s) && !s.hidden && !s.name.starts_with("Dockerfile"))
        .map(|s| s.name.as_str())
        .chain([CONTAINERFILE])
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

type State = (ParseState, HighlightState);

/// A run of one style within a line, from the line's start; no colour is
/// the skin's text colour.
#[derive(Clone, Debug, PartialEq)]
struct Span {
    range: Range<u32>,
    color: Option<Color32>,
    italic: bool,
    underline: bool,
}

#[derive(Clone)]
struct Line {
    /// Where the line starts in the text, and its length with its newline.
    start: usize,
    len: usize,
    /// The parser's state at the line's start, as last coloured.
    state: Option<State>,
    spans: Vec<Span>,
    /// Coloured from `state` as the line now reads. Two fresh lines in a
    /// row always agree: the second's state is where the first ended.
    fresh: bool,
}

impl Line {
    fn new(start: usize, len: usize) -> Self {
        Line {
            start,
            len,
            state: None,
            spans: Vec::new(),
            fresh: false,
        }
    }
}

/// One text's colours, kept between edits.
#[derive(Clone)]
pub struct Highlighter {
    /// The language by name, or none for plain text.
    syntax: Option<String>,
    dark: bool,
    text: String,
    lines: Vec<Line>,
    /// Lines before this are coloured right; this one's state is right.
    valid: usize,
    /// Changes whenever what `job` would make does.
    generation: u64,
}

impl Highlighter {
    pub fn new(syntax: Option<String>, dark: bool) -> Self {
        let mut h = Highlighter {
            syntax,
            dark,
            text: String::new(),
            lines: vec![Line::new(0, 0)],
            valid: 0,
            generation: 0,
        };
        h.restart();
        h
    }

    /// A number that changes whenever the colours or text do.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Colours with another language, or the other theme, from the top.
    pub fn set(&mut self, syntax: Option<String>, dark: bool) {
        if syntax != self.syntax || dark != self.dark {
            (self.syntax, self.dark) = (syntax, dark);
            self.restart();
        }
    }

    fn restart(&mut self) {
        for line in &mut self.lines {
            (line.fresh, line.state) = (false, None);
        }
        self.valid = 0;
        self.lines[0].state = self.initial();
        self.generation += 1;
    }

    fn active(&self) -> Option<(&'static SyntaxSet, &'static SyntaxReference)> {
        if self.text.len() > MOST_BYTES {
            return None;
        }
        find(self.syntax.as_deref()?)
    }

    fn initial(&self) -> Option<State> {
        let (_, syntax) = self.active()?;
        Some((
            ParseState::new(syntax),
            HighlightState::new(&Styler::new(theme(self.dark)), ScopeStack::new()),
        ))
    }

    /// Takes in the text as it now reads: lines outside the edit keep their
    /// colours, and colouring goes back to the edit's first line.
    pub fn update(&mut self, text: &str) {
        if text == self.text {
            return;
        }
        let was_active = self.active().is_some();
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - prefix;
        let suffix = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        // The line the edit starts in, and the first after it whose text and
        // the newline before it are untouched.
        let a = self.lines.partition_point(|l| l.start <= prefix) - 1;
        let tail_start = old.len() - suffix;
        let b = self.lines.partition_point(|l| l.start <= tail_start);
        let delta = new.len() as isize - old.len() as isize;
        let from = self.lines[a].start;
        // The edited lines start before `until`: line b's new start, else
        // past the end, so a text ending in a newline has an empty last line.
        let (until, end) = match self.lines.get(b) {
            Some(line) => {
                let at = (line.start as isize + delta) as usize;
                (at, at)
            }
            None => (new.len() + 1, new.len()),
        };
        let mut starts = vec![from];
        starts.extend(
            text[from..end]
                .match_indices('\n')
                .map(|(i, _)| from + i + 1)
                .filter(|&s| s < until),
        );
        let mut middle: Vec<Line> = starts
            .iter()
            .enumerate()
            .map(|(i, &s)| Line::new(s, starts.get(i + 1).copied().unwrap_or(end) - s))
            .collect();
        middle[0].state = self.lines[a].state.clone();
        let mut tail = self.lines.split_off(b);
        for line in &mut tail {
            line.start = (line.start as isize + delta) as usize;
        }
        self.lines.truncate(a);
        self.lines.extend(middle);
        self.lines.extend(tail);
        self.valid = self.valid.min(a);
        self.text = text.to_string();
        if self.active().is_some() != was_active {
            self.restart();
        }
        self.generation += 1;
    }

    /// Whether there's colouring still to do.
    pub fn pending(&self) -> bool {
        self.active().is_some() && self.valid < self.lines.len()
    }

    /// Colours lines for up to `budget`. Whether it's all done.
    pub fn advance(&mut self, budget: Duration) -> bool {
        let Some((set, syntax)) = self.active() else {
            self.valid = self.lines.len();
            return true;
        };
        let styler = Styler::new(theme(self.dark));
        let default = theme(self.dark).settings.foreground;
        let deadline = Instant::now() + budget;
        let n = self.lines.len();
        if self.valid >= n {
            return true;
        }
        let mut carry = self.lines[self.valid].state.clone().unwrap_or_else(|| {
            (
                ParseState::new(syntax),
                HighlightState::new(&styler, ScopeStack::new()),
            )
        });
        let mut done = 0;
        while self.valid < n {
            let i = self.valid;
            let line = &self.lines[i];
            if line.fresh && line.state.as_ref() == Some(&carry) {
                // Coloured right already, and so is every fresh line after
                // it; the state after them comes from the last of them.
                let mut j = i;
                while j + 1 < n && self.lines[j + 1].fresh {
                    j += 1;
                }
                self.valid = j;
                carry = self.lines[j]
                    .state
                    .clone()
                    .expect("fresh lines have a state");
            }
            let i = self.valid;
            let (start, len) = (self.lines[i].start, self.lines[i].len);
            let before = carry.clone();
            let spans = colour(
                &self.text[start..start + len],
                &mut carry,
                set,
                &styler,
                default,
            );
            let line = &mut self.lines[i];
            let changed =
                !line.fresh || line.spans != spans || line.state.as_ref() != Some(&before);
            (line.state, line.spans, line.fresh) = (Some(before), spans, true);
            if changed {
                self.generation += 1;
            }
            self.valid += 1;
            done += 1;
            if done % 32 == 0 && Instant::now() >= deadline {
                break;
            }
        }
        if self.valid < n {
            // Where colouring picks up next.
            let next = &mut self.lines[self.valid];
            if next.state.as_ref() != Some(&carry) {
                (next.state, next.fresh) = (Some(carry), false);
            }
            return false;
        }
        true
    }

    /// The text as a layout job: coloured lines in their colours, the rest
    /// in `plain`.
    pub fn job(&self, font: &FontId, plain: Color32) -> LayoutJob {
        self.job_coloured(font, plain, true)
    }

    /// [`Self::job`], with every span in `plain` unless `colours`.
    fn job_coloured(&self, font: &FontId, plain: Color32, colours: bool) -> LayoutJob {
        let mut job = LayoutJob {
            text: self.text.clone(),
            ..Default::default()
        };
        let format = |color: Option<Color32>, italic: bool, underline: bool| {
            let color = color.filter(|_| colours).unwrap_or(plain);
            TextFormat {
                font_id: font.clone(),
                color,
                italics: italic,
                underline: if underline {
                    Stroke::new(1.0, color)
                } else {
                    Stroke::NONE
                },
                ..Default::default()
            }
        };
        let colouring = self.active().is_some();
        let mut plain_from: Option<usize> = None;
        for line in &self.lines {
            let covers = line
                .spans
                .last()
                .is_some_and(|s| s.range.end as usize == line.len);
            if !colouring || !covers {
                plain_from.get_or_insert(line.start);
                continue;
            }
            if let Some(from) = plain_from.take()
                && from < line.start
            {
                job.sections
                    .push(section(from..line.start, format(None, false, false)));
            }
            for span in &line.spans {
                let range =
                    line.start + span.range.start as usize..line.start + span.range.end as usize;
                job.sections.push(section(
                    range,
                    format(span.color, span.italic, span.underline),
                ));
            }
        }
        if let Some(from) = plain_from
            && from < self.text.len()
        {
            job.sections
                .push(section(from..self.text.len(), format(None, false, false)));
        }
        if job.sections.is_empty() {
            job.sections
                .push(section(0..self.text.len(), format(None, false, false)));
        }
        job
    }
}

fn section(range: Range<usize>, format: TextFormat) -> LayoutSection {
    LayoutSection {
        leading_space: 0.0,
        byte_range: ByteIndex(range.start)..ByteIndex(range.end),
        format,
    }
}

/// One line's spans, moving `state` past it.
fn colour(
    line: &str,
    state: &mut State,
    set: &SyntaxSet,
    styler: &Styler,
    default: Option<syntect::highlighting::Color>,
) -> Vec<Span> {
    let whole = || {
        vec![Span {
            range: 0..line.len() as u32,
            color: None,
            italic: false,
            underline: false,
        }]
    };
    if line.is_empty() {
        return Vec::new();
    }
    if line.len() > LONGEST_LINE {
        return whole();
    }
    let Ok(ops) = state.0.parse_line(line, set) else {
        return whole();
    };
    let mut spans: Vec<Span> = Vec::new();
    for (style, _, range) in RangedHighlightIterator::new(&mut state.1, &ops, line, styler) {
        let fg = style.foreground;
        let color = (Some(fg) != default).then(|| Color32::from_rgb(fg.r, fg.g, fg.b));
        let span = Span {
            range: range.start as u32..range.end as u32,
            color,
            italic: style.font_style.contains(FontStyle::ITALIC),
            underline: style.font_style.contains(FontStyle::UNDERLINE),
        };
        // Runs of one style are one span.
        match spans.last_mut() {
            Some(last)
                if last.range.end == span.range.start
                    && (&last.color, last.italic, last.underline)
                        == (&span.color, span.italic, span.underline) =>
            {
                last.range.end = span.range.end
            }
            _ => spans.push(span),
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(h: &mut Highlighter) {
        while !h.advance(Duration::from_secs(5)) {}
    }

    /// Colours `text` from nothing, for comparing with what edits made.
    fn fresh(text: &str) -> Highlighter {
        let mut h = Highlighter::new(Some("Rust".into()), true);
        h.update(text);
        done(&mut h);
        h
    }

    fn sections(h: &Highlighter) -> Vec<(Range<usize>, Color32)> {
        h.job(&FontId::monospace(12.0), Color32::WHITE)
            .sections
            .iter()
            .map(|s| (s.byte_range.start.0..s.byte_range.end.0, s.format.color))
            .collect()
    }

    fn starts(h: &Highlighter) -> Vec<usize> {
        h.lines.iter().map(|l| l.start).collect()
    }

    #[test]
    fn finds_languages_by_name_and_first_line() {
        assert_eq!(detect(Some("main.rs"), "").as_deref(), Some("Rust"));
        assert_eq!(detect(Some("Makefile"), "").as_deref(), Some("Makefile"));
        assert_eq!(detect(Some("Cargo.toml"), "").as_deref(), Some("TOML"));
        assert_eq!(
            detect(None, "#!/bin/sh\necho hi\n").as_deref(),
            Some("Bourne Again Shell (bash)")
        );
        assert_eq!(detect(Some("notes.txt"), "hello"), None);
        for name in [
            "Containerfile",
            "Dockerfile",
            "Containerfile.dev",
            "app.containerfile",
            "x/Dockerfile.prod",
        ] {
            assert_eq!(
                detect(Some(name), "# a comment").as_deref(),
                Some(CONTAINERFILE),
                "{name}"
            );
        }
        assert_eq!(detect(None, "FROM alpine").as_deref(), Some(CONTAINERFILE));
        assert_eq!(detect(Some("dockerfiles.md"), ""), detect(Some("x.md"), ""));
        assert!(languages().contains(&"Rust"));
        assert_eq!(language_for("rust").as_deref(), Some("Rust"));
        assert_eq!(language_for("toml").as_deref(), Some("TOML"));
        assert_eq!(
            language_for("Containerfile").as_deref(),
            Some(CONTAINERFILE)
        );
        assert_eq!(
            language_for("sh").as_deref(),
            Some("Bourne Again Shell (bash)")
        );
        assert_eq!(language_for(""), None);
        assert_eq!(language_for("nonsense"), None);
    }

    #[test]
    fn lines_follow_the_text() {
        let mut h = Highlighter::new(None, true);
        h.update("a\nbb\n");
        assert_eq!(starts(&h), [0, 2, 5]);
        h.update("a\nbXb\nc");
        assert_eq!(starts(&h), [0, 2, 6]);
        h.update("");
        assert_eq!(starts(&h), [0]);
        h.update("\n\n");
        assert_eq!(starts(&h), [0, 1, 2]);
    }

    #[test]
    fn edits_colour_as_a_fresh_start_does() {
        let edits = [
            "fn main() {\n    let x = 1;\n}\n",
            "fn main() {\n    let x = \"a\";\n}\n",
            "fn main() {\n    /* let x = \"a\";\n}\n",
            "fn main() {\n    /* let x = \"a\"; */\n}\n",
            "// top\nfn main() {\n    /* let x = \"a\"; */\n}\n",
            "// top\nfn main() {\n}\n",
            "",
            "struct A;\n",
        ];
        let mut h = Highlighter::new(Some("Rust".into()), true);
        for text in edits {
            h.update(text);
            done(&mut h);
            assert_eq!(starts(&h), starts(&fresh(text)), "{text:?}");
            assert_eq!(sections(&h), sections(&fresh(text)), "{text:?}");
        }
    }

    #[test]
    fn an_edit_recolours_little() {
        let text: String = (0..2000).map(|i| format!("let v{i} = {i};\n")).collect();
        let mut h = fresh(&text);
        let edited = text.replacen("let v5 =", "let v5x =", 1);
        h.update(&edited);
        assert!(h.valid <= 5);
        // One line's worth, then the rest are known to be right.
        assert!(h.advance(Duration::from_secs(5)));
        assert_eq!(sections(&h), sections(&fresh(&edited)));
    }

    #[test]
    fn colouring_stopped_part_way_carries_on_right() {
        let text: String = (0..3000)
            .map(|i| format!("let s{i} = \"{i}\";\n"))
            .collect();
        let mut h = fresh(&text);
        // Opening a comment changes every line after it.
        let edited = format!("/*\n{text}");
        h.update(&edited);
        let mut rounds = 0;
        while !h.advance(Duration::ZERO) {
            rounds += 1;
        }
        assert!(rounds > 1);
        assert_eq!(sections(&h), sections(&fresh(&edited)));
    }

    #[test]
    fn toml_is_coloured() {
        let mut h = Highlighter::new(Some("TOML".into()), true);
        h.update("[package]\nname = \"text-editor\"\n");
        done(&mut h);
        let colours: std::collections::HashSet<Color32> =
            sections(&h).into_iter().map(|(_, c)| c).collect();
        assert!(colours.len() >= 3, "{colours:?}");
    }

    #[test]
    fn plain_text_is_the_skins_colour() {
        let mut h = Highlighter::new(None, true);
        h.update("hello\n");
        assert_eq!(sections(&h), [(0..6, Color32::WHITE)]);
        assert!(!h.pending());
    }

    /// Each piece of `text` and the innermost scope it's in, Containerfile's.
    fn scopes(text: &str) -> Vec<(String, String)> {
        let (set, syntax) = find(CONTAINERFILE).unwrap();
        let (mut state, mut stack) = (ParseState::new(syntax), ScopeStack::new());
        let mut out = Vec::new();
        for line in text.split_inclusive('\n') {
            let mut at = 0;
            for (i, op) in state.parse_line(line, set).unwrap() {
                if i > at {
                    let scope = stack
                        .as_slice()
                        .last()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    out.push((line[at..i].to_string(), scope));
                }
                stack.apply(&op).unwrap();
                at = i;
            }
            let scope = stack
                .as_slice()
                .last()
                .map(|s| s.to_string())
                .unwrap_or_default();
            out.push((line[at..].to_string(), scope));
        }
        out
    }

    #[test]
    fn colours_a_containerfile() {
        let text = "# syntax=docker/dockerfile:1\n\
            FROM --platform=$BUILDPLATFORM rust:${V}-slim AS build\n\
            RUN apt-get update \\\n    && cargo build\n\
            ENV PORT=8080\n\
            COPY --from=build /a /b\n\
            RUN <<EOT\nset -e\nEOT\n\
            COPY <<EOF /etc/x\nFROM y\nEOF\n\
            EXPOSE 53/udp\n\
            CMD [\"app\", \\\n     \"--serve\"]\n\
            USER app\n";
        let scopes = scopes(text);
        let scope = |piece: &str, nth: usize| {
            scopes
                .iter()
                .filter(|(p, _)| p == piece)
                .nth(nth)
                .map(|(_, s)| s.clone())
                .unwrap_or_default()
        };
        assert!(scope("syntax", 0).starts_with("keyword.other.directive"));
        assert!(scope("--platform", 0).starts_with("entity.other.attribute-name"));
        assert!(scope("BUILDPLATFORM", 0).starts_with("variable.other"));
        assert!(scope("rust:", 0).starts_with("entity.name.class"));
        assert!(scope("build", 0).starts_with("entity.name.function"));
        // The RUN line's continuation is still bash, and the instruction after it isn't.
        assert!(scope("cargo", 0).starts_with("variable.function.shell"));
        assert!(scope("ENV", 0).starts_with("keyword.control"));
        assert!(scope("PORT", 0).starts_with("variable.other.readwrite"));
        assert!(
            scope("build", 1).starts_with("entity.name.function"),
            "--from=build"
        );
        // Heredocs: bash to EOT; a COPY's text to EOF, its FROM not an instruction.
        assert!(scope("set", 0).starts_with("variable.function.shell"));
        assert!(scope("EOT", 0).starts_with("keyword.operator.heredoc"));
        assert!(!scope("FROM", 1).starts_with("keyword"));
        assert!(scope("53", 0).starts_with("constant.numeric"));
        assert!(
            scope("--serve", 0).starts_with("string.quoted"),
            "an array across lines"
        );
        assert!(scope("USER", 0).starts_with("keyword.control"));
    }
}
