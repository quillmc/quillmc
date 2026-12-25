//! Comprehensive text formatting and component API supporting:
//! - LEGACY: `&a`, `§c` color and formatting codes
//! - LEGACY HEX: `&#rrggbb` (Bungee/Spigot format)
//! - HEX: `<#rrggbb>` format
//! - MINIMESSAGE: `<red>`, `<bold>`, `<gradient:#start:#end>` and closing tags

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl TextColor {
    pub const BLACK: Self = Self::rgb(0x00, 0x00, 0x00);
    pub const DARK_BLUE: Self = Self::rgb(0x00, 0x00, 0xAA);
    pub const DARK_GREEN: Self = Self::rgb(0x00, 0xAA, 0x00);
    pub const DARK_AQUA: Self = Self::rgb(0x00, 0xAA, 0xAA);
    pub const DARK_RED: Self = Self::rgb(0xAA, 0x00, 0x00);
    pub const DARK_PURPLE: Self = Self::rgb(0xAA, 0x00, 0xAA);
    pub const GOLD: Self = Self::rgb(0xFF, 0xAA, 0x00);
    pub const GRAY: Self = Self::rgb(0xAA, 0xAA, 0xAA);
    pub const DARK_GRAY: Self = Self::rgb(0x55, 0x55, 0x55);
    pub const BLUE: Self = Self::rgb(0x55, 0x55, 0xFF);
    pub const GREEN: Self = Self::rgb(0x55, 0xFF, 0x55);
    pub const AQUA: Self = Self::rgb(0x55, 0xFF, 0xFF);
    pub const RED: Self = Self::rgb(0xFF, 0x55, 0x55);
    pub const LIGHT_PURPLE: Self = Self::rgb(0xFF, 0x55, 0xFF);
    pub const YELLOW: Self = Self::rgb(0xFF, 0xFF, 0x55);
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim().trim_start_matches('#');
        if hex.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self::rgb(r, g, b))
    }

    pub fn to_hex_string(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn to_legacy_hex(&self) -> String {
        format!(
            "§x§{:x}§{:x}§{:x}§{:x}§{:x}§{:x}",
            self.r >> 4,
            self.r & 0xf,
            self.g >> 4,
            self.g & 0xf,
            self.b >> 4,
            self.b & 0xf
        )
    }

    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let r = (f32::from(self.r) + (f32::from(other.r) - f32::from(self.r)) * t) as u8;
        let g = (f32::from(self.g) + (f32::from(other.g) - f32::from(self.g)) * t) as u8;
        let b = (f32::from(self.b) + (f32::from(other.b) - f32::from(self.b)) * t) as u8;
        Self::rgb(r, g, b)
    }

    pub fn from_code(code: char) -> Option<Self> {
        match code.to_ascii_lowercase() {
            '0' => Some(Self::BLACK),
            '1' => Some(Self::DARK_BLUE),
            '2' => Some(Self::DARK_GREEN),
            '3' => Some(Self::DARK_AQUA),
            '4' => Some(Self::DARK_RED),
            '5' => Some(Self::DARK_PURPLE),
            '6' => Some(Self::GOLD),
            '7' => Some(Self::GRAY),
            '8' => Some(Self::DARK_GRAY),
            '9' => Some(Self::BLUE),
            'a' => Some(Self::GREEN),
            'b' => Some(Self::AQUA),
            'c' => Some(Self::RED),
            'd' => Some(Self::LIGHT_PURPLE),
            'e' => Some(Self::YELLOW),
            'f' => Some(Self::WHITE),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClickAction {
    OpenUrl(String),
    RunCommand(String),
    SuggestCommand(String),
    CopyToClipboard(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TextStyle {
    pub color: Option<TextColor>,
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub strikethrough: bool,
    pub obfuscated: bool,
    pub click_event: Option<ClickAction>,
    pub hover_text: Option<String>,
}

impl TextStyle {
    pub fn reset_decorations(&mut self) {
        self.bold = false;
        self.italic = false;
        self.underlined = false;
        self.strikethrough = false;
        self.obfuscated = false;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSpan {
    pub text: String,
    pub style: TextStyle,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Component {
    pub spans: Vec<TextSpan>,
}

impl Component {
    pub fn empty() -> Self {
        Self { spans: Vec::new() }
    }

    pub fn text(s: impl Into<String>) -> Self {
        Self {
            spans: vec![TextSpan {
                text: s.into(),
                style: TextStyle::default(),
            }],
        }
    }

    pub fn push_span(&mut self, text: impl Into<String>, style: TextStyle) {
        let text = text.into();
        if !text.is_empty() {
            self.spans.push(TextSpan { text, style });
        }
    }

    /// Parses standard Minecraft legacy format (`&a`, `&l`, `§c`, etc.).
    pub fn from_legacy(input: &str) -> Self {
        Self::parse_legacy_internal(input, false)
    }

    /// Parses legacy format with hex support (`&#rrggbb` and `&a`).
    pub fn from_legacy_hex(input: &str) -> Self {
        Self::parse_legacy_internal(input, true)
    }

    /// Parses hex tags `<#rrggbb>` as well as `&#rrggbb` and legacy codes.
    pub fn from_hex(input: &str) -> Self {
        let mut converted = String::new();
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '<' && chars.peek() == Some(&'#') {
                chars.next(); // consume '#'
                let mut hex = String::new();
                while let Some(&h) = chars.peek() {
                    if h == '>' {
                        chars.next();
                        break;
                    }
                    hex.push(h);
                    chars.next();
                }
                if hex.len() == 6 {
                    converted.push_str("&#");
                    converted.push_str(&hex);
                }
            } else {
                converted.push(c);
            }
        }
        Self::from_legacy_hex(&converted)
    }

    /// Converts Minecraft legacy formatting codes (`&c`, `§a`, `&#rrggbb`, `&x&r&r...`) to MiniMessage tags.
    /// Preserves literal text inside `<...>` tags and unformatted `&` characters.
    pub fn legacy_to_mini_message(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut chars = input.chars().peekable();
        let mut in_tag = false;

        while let Some(c) = chars.next() {
            if c == '<' {
                in_tag = true;
                out.push(c);
                continue;
            }
            if c == '>' && in_tag {
                in_tag = false;
                out.push(c);
                continue;
            }

            if !in_tag && (c == '&' || c == '§') {
                // Check for &#rrggbb
                if chars.peek() == Some(&'#') {
                    let mut clone = chars.clone();
                    clone.next(); // consume '#'
                    let mut hex = String::with_capacity(6);
                    for _ in 0..6 {
                        if let Some(h) = clone.next() {
                            if h.is_ascii_hexdigit() {
                                hex.push(h);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    if hex.len() == 6 {
                        chars.next(); // consume '#'
                        for _ in 0..6 {
                            chars.next();
                        }
                        out.push_str(&format!("<#{hex}>"));
                        continue;
                    }
                }

                // Check for &x&r&r&g&g&b&b (Bungee format)
                if chars.peek() == Some(&'x') || chars.peek() == Some(&'X') {
                    let mut clone = chars.clone();
                    clone.next(); // 'x'
                    let mut hex = String::with_capacity(6);
                    let mut valid = true;
                    for _ in 0..6 {
                        if let (Some(sep), Some(h)) = (clone.next(), clone.next()) {
                            if (sep == '&' || sep == '§') && h.is_ascii_hexdigit() {
                                hex.push(h);
                            } else {
                                valid = false;
                                break;
                            }
                        } else {
                            valid = false;
                            break;
                        }
                    }
                    if valid && hex.len() == 6 {
                        chars.next(); // 'x'
                        for _ in 0..12 {
                            chars.next();
                        }
                        out.push_str(&format!("<#{hex}>"));
                        continue;
                    }
                }

                // Standard legacy color or formatting code
                if let Some(&code) = chars.peek() {
                    let tag = match code {
                        '0' => Some("<black>"),
                        '1' => Some("<dark_blue>"),
                        '2' => Some("<dark_green>"),
                        '3' => Some("<dark_aqua>"),
                        '4' => Some("<dark_red>"),
                        '5' => Some("<dark_purple>"),
                        '6' => Some("<gold>"),
                        '7' => Some("<gray>"),
                        '8' => Some("<dark_gray>"),
                        '9' => Some("<blue>"),
                        'a' | 'A' => Some("<green>"),
                        'b' | 'B' => Some("<aqua>"),
                        'c' | 'C' => Some("<red>"),
                        'd' | 'D' => Some("<light_purple>"),
                        'e' | 'E' => Some("<yellow>"),
                        'f' | 'F' => Some("<white>"),
                        'k' | 'K' => Some("<obf>"),
                        'l' | 'L' => Some("<bold>"),
                        'm' | 'M' => Some("<st>"),
                        'n' | 'N' => Some("<u>"),
                        'o' | 'O' => Some("<i>"),
                        'r' | 'R' => Some("<reset>"),
                        _ => None,
                    };

                    if let Some(t) = tag {
                        chars.next(); // consume the code char
                        out.push_str(t);
                        continue;
                    }
                }
            }

            out.push(c);
        }

        out
    }

    /// Automatically detects and parses MiniMessage, Legacy HEX, or Legacy format.
    pub fn smart_parse(input: &str) -> Self {
        let converted = Self::legacy_to_mini_message(input);
        Self::from_mini_message(&converted)
    }

    /// Parses Adventure-style MiniMessage (`<red>`, `<bold>`, `<#rrggbb>`, `<gradient:#start:#end>`).
    pub fn from_mini_message(input: &str) -> Self {
        let mut component = Self::empty();
        let mut style = TextStyle::default();
        let mut style_stack: Vec<TextStyle> = Vec::new();
        let mut chars = input.chars().peekable();
        let mut current_text = String::new();

        while let Some(c) = chars.next() {
            if c != '<' {
                current_text.push(c);
                continue;
            }

            let mut tag = String::new();
            let mut closed = false;
            let mut in_quote: Option<char> = None;
            while let Some(&t) = chars.peek() {
                chars.next();
                if in_quote.is_none() && (t == '\'' || t == '"') {
                    in_quote = Some(t);
                } else if in_quote == Some(t) {
                    in_quote = None;
                } else if t == '>' && in_quote.is_none() {
                    closed = true;
                    break;
                }
                tag.push(t);
            }

            if !closed {
                current_text.push('<');
                current_text.push_str(&tag);
                continue;
            }

            let tag = tag.trim();

            // Check for gradient tag: <gradient:#start:#end>text</gradient>
            if let Some(stripped) = tag.strip_prefix("gradient:") {
                let parts: Vec<&str> = stripped.split(':').collect();
                if parts.len() == 2
                    && let (Some(c1), Some(c2)) =
                        (TextColor::from_hex(parts[0]), TextColor::from_hex(parts[1]))
                {
                    if !current_text.is_empty() {
                        component.push_span(std::mem::take(&mut current_text), style.clone());
                    }

                    // Collect content until </gradient>
                    let mut gradient_content = String::new();
                    while let Some(gc) = chars.next() {
                        if gc == '<' {
                            let mut close_tag = String::new();
                            while let Some(&gt) = chars.peek() {
                                chars.next();
                                if gt == '>' {
                                    break;
                                }
                                close_tag.push(gt);
                            }
                            if close_tag == "/gradient" {
                                break;
                            } else {
                                gradient_content.push('<');
                                gradient_content.push_str(&close_tag);
                                gradient_content.push('>');
                            }
                        } else {
                            gradient_content.push(gc);
                        }
                    }

                    let total_chars = gradient_content.chars().count();
                    if total_chars > 0 {
                        for (idx, ch) in gradient_content.chars().enumerate() {
                            let t = if total_chars <= 1 {
                                0.0
                            } else {
                                idx as f32 / (total_chars - 1) as f32
                            };
                            let mut grad_style = style.clone();
                            grad_style.color = Some(c1.lerp(&c2, t));
                            component.push_span(ch.to_string(), grad_style);
                        }
                    }
                    continue;
                }
            }

            // Normal closing tag
            if let Some(tag_name) = tag.strip_prefix('/') {
                if !current_text.is_empty() {
                    component.push_span(std::mem::take(&mut current_text), style.clone());
                }
                match tag_name {
                    "bold" | "b" => style.bold = false,
                    "italic" | "i" => style.italic = false,
                    "underlined" | "u" => style.underlined = false,
                    "strikethrough" | "s" | "st" => style.strikethrough = false,
                    "obfuscated" | "obf" => style.obfuscated = false,
                    "click" => style.click_event = None,
                    "hover" => style.hover_text = None,
                    _ => {
                        // Pop enclosing style from stack if available
                        if let Some(prev) = style_stack.pop() {
                            style = prev;
                        } else {
                            style.color = None;
                        }
                    }
                }
                continue;
            }

            // Opening tag
            if !current_text.is_empty() {
                component.push_span(std::mem::take(&mut current_text), style.clone());
            }

            // Check for click action: <click:action:value>
            if let Some(click_content) = tag.strip_prefix("click:")
                && let Some((action, val)) = click_content.split_once(':')
            {
                let val = val.trim_matches('\'').trim_matches('"');
                let act = match action {
                    "open_url" | "url" => Some(ClickAction::OpenUrl(val.to_string())),
                    "run_command" | "run" => Some(ClickAction::RunCommand(val.to_string())),
                    "suggest_command" | "suggest" => {
                        Some(ClickAction::SuggestCommand(val.to_string()))
                    }
                    "copy_to_clipboard" | "copy" => {
                        Some(ClickAction::CopyToClipboard(val.to_string()))
                    }
                    _ => None,
                };
                if let Some(act) = act {
                    style_stack.push(style.clone());
                    style.click_event = Some(act);
                    continue;
                }
            }

            // Check for hover text: <hover:show_text:value>
            if let Some(hover_content) = tag.strip_prefix("hover:") {
                let val = hover_content
                    .strip_prefix("show_text:")
                    .unwrap_or(hover_content);
                let val = val.trim_matches('\'').trim_matches('"');
                let unescaped = val
                    .replace("\\n", "\n")
                    .replace("<newline>", "\n")
                    .replace("<br>", "\n");
                style_stack.push(style.clone());
                style.hover_text = Some(unescaped);
                continue;
            }

            // Check for hex color: <#rrggbb> or <color:#rrggbb>
            let color_tag = tag.strip_prefix("color:").unwrap_or(tag);
            if let Some(hex_color) = TextColor::from_hex(color_tag) {
                style_stack.push(style.clone());
                style.color = Some(hex_color);
                continue;
            }

            match tag {
                "bold" | "b" => style.bold = true,
                "italic" | "i" => style.italic = true,
                "underlined" | "u" => style.underlined = true,
                "strikethrough" | "s" | "st" => style.strikethrough = true,
                "obfuscated" | "obf" => style.obfuscated = true,
                "reset" | "r" => {
                    style = TextStyle::default();
                    style_stack.clear();
                }
                "black" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::BLACK);
                }
                "dark_blue" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_BLUE);
                }
                "dark_green" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_GREEN);
                }
                "dark_aqua" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_AQUA);
                }
                "dark_red" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_RED);
                }
                "dark_purple" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_PURPLE);
                }
                "gold" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::GOLD);
                }
                "gray" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::GRAY);
                }
                "dark_gray" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::DARK_GRAY);
                }
                "blue" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::BLUE);
                }
                "green" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::GREEN);
                }
                "aqua" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::AQUA);
                }
                "red" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::RED);
                }
                "light_purple" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::LIGHT_PURPLE);
                }
                "yellow" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::YELLOW);
                }
                "white" => {
                    style_stack.push(style.clone());
                    style.color = Some(TextColor::WHITE);
                }
                "newline" | "br" => {
                    current_text.push('\n');
                }
                _ => {
                    // Unknown tag, treat as literal text
                    current_text.push('<');
                    current_text.push_str(tag);
                    current_text.push('>');
                }
            }
        }

        if !current_text.is_empty() {
            component.push_span(current_text, style);
        }

        component
    }

    fn parse_legacy_internal(input: &str, support_hex: bool) -> Self {
        let mut component = Self::empty();
        let mut style = TextStyle::default();
        let mut current_text = String::new();
        let mut chars = input.chars().peekable();

        while let Some(c) = chars.next() {
            if c != '&' && c != '§' {
                current_text.push(c);
                continue;
            }

            // Check for &#rrggbb (Legacy HEX)
            if support_hex && chars.peek() == Some(&'#') {
                chars.next(); // consume '#'
                let mut hex_str = String::new();
                for _ in 0..6 {
                    if let Some(&h) = chars.peek()
                        && h.is_ascii_hexdigit()
                    {
                        hex_str.push(h);
                        chars.next();
                        continue;
                    }
                    break;
                }
                if hex_str.len() == 6 {
                    if let Some(color) = TextColor::from_hex(&hex_str) {
                        if !current_text.is_empty() {
                            component.push_span(std::mem::take(&mut current_text), style.clone());
                        }
                        style.color = Some(color);
                        style.reset_decorations();
                        continue;
                    }
                } else {
                    current_text.push('&');
                    current_text.push('#');
                    current_text.push_str(&hex_str);
                    continue;
                }
            }

            let Some(code) = chars.next() else {
                current_text.push(c);
                break;
            };

            if let Some(color) = TextColor::from_code(code) {
                if !current_text.is_empty() {
                    component.push_span(std::mem::take(&mut current_text), style.clone());
                }
                style.color = Some(color);
                style.reset_decorations();
            } else {
                let code_lower = code.to_ascii_lowercase();
                if matches!(code_lower, 'l' | 'o' | 'n' | 'm' | 'k' | 'r')
                    && !current_text.is_empty()
                {
                    component.push_span(std::mem::take(&mut current_text), style.clone());
                }
                match code_lower {
                    'l' => style.bold = true,
                    'o' => style.italic = true,
                    'n' => style.underlined = true,
                    'm' => style.strikethrough = true,
                    'k' => style.obfuscated = true,
                    'r' => style = TextStyle::default(),
                    _ => {
                        current_text.push(c);
                        current_text.push(code);
                    }
                }
            }
        }

        if !current_text.is_empty() {
            component.push_span(current_text, style);
        }

        component
    }

    /// Serializes into a standard Minecraft JSON chat component conforming to 1.20.5+ / 26.3 codec.
    pub fn to_json_value(&self) -> serde_json::Value {
        let span_to_json = |span: &TextSpan| {
            let mut obj = serde_json::Map::new();
            obj.insert("text".into(), span.text.clone().into());
            if let Some(c) = &span.style.color {
                obj.insert("color".into(), c.to_hex_string().into());
            }
            if span.style.bold {
                obj.insert("bold".into(), true.into());
            }
            if span.style.italic {
                obj.insert("italic".into(), true.into());
            }
            if span.style.underlined {
                obj.insert("underlined".into(), true.into());
            }
            if span.style.strikethrough {
                obj.insert("strikethrough".into(), true.into());
            }
            if span.style.obfuscated {
                obj.insert("obfuscated".into(), true.into());
            }
            if let Some(click) = &span.style.click_event {
                let (action, key, val) = match click {
                    ClickAction::OpenUrl(url) => ("open_url", "url", url.as_str()),
                    ClickAction::RunCommand(cmd) => ("run_command", "command", cmd.as_str()),
                    ClickAction::SuggestCommand(cmd) => {
                        ("suggest_command", "command", cmd.as_str())
                    }
                    ClickAction::CopyToClipboard(val) => {
                        ("copy_to_clipboard", "value", val.as_str())
                    }
                };
                let event_json = serde_json::json!({
                    "action": action,
                    key: val
                });
                obj.insert("click_event".into(), event_json);
            }
            if let Some(hover) = &span.style.hover_text {
                let hover_comp = Component::smart_parse(hover).to_json_value();
                let event_json = serde_json::json!({
                    "action": "show_text",
                    "value": hover_comp
                });
                obj.insert("hover_event".into(), event_json);
            }
            serde_json::Value::Object(obj)
        };

        match self.spans.as_slice() {
            [] => serde_json::json!({ "text": "" }),
            [one] => span_to_json(one),
            many => serde_json::json!({
                "text": "",
                "extra": many.iter().map(span_to_json).collect::<Vec<_>>()
            }),
        }
    }

    /// Serializes into a legacy Minecraft `§` string with 24-bit `§x§r§r§g§g§b§b` hex support.
    pub fn to_legacy_string(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            if let Some(c) = &span.style.color {
                out.push_str(&c.to_legacy_hex());
            }
            if span.style.bold {
                out.push_str("§l");
            }
            if span.style.italic {
                out.push_str("§o");
            }
            if span.style.underlined {
                out.push_str("§n");
            }
            if span.style.strikethrough {
                out.push_str("§m");
            }
            if span.style.obfuscated {
                out.push_str("§k");
            }
            out.push_str(&span.text);
        }
        out
    }

    /// Extracts raw plain text without any formatting codes or colors.
    pub fn to_plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy() {
        let comp = Component::from_legacy("&aGreen &lBold&r Plain");
        assert_eq!(comp.spans.len(), 3);
        assert_eq!(comp.spans[0].text, "Green ");
        assert_eq!(comp.spans[0].style.color, Some(TextColor::GREEN));
        assert!(!comp.spans[0].style.bold);
        assert_eq!(comp.spans[1].text, "Bold");
        assert!(comp.spans[1].style.bold);
        assert_eq!(comp.spans[2].text, " Plain");
        assert!(!comp.spans[2].style.bold);
    }

    #[test]
    fn test_legacy_hex() {
        let comp = Component::from_legacy_hex("&#ff55aaCustom Hex &bAqua");
        assert_eq!(comp.spans.len(), 2);
        assert_eq!(comp.spans[0].text, "Custom Hex ");
        assert_eq!(
            comp.spans[0].style.color,
            Some(TextColor::rgb(0xff, 0x55, 0xaa))
        );
        assert_eq!(comp.spans[1].text, "Aqua");
        assert_eq!(comp.spans[1].style.color, Some(TextColor::AQUA));
    }

    #[test]
    fn test_hex_tag() {
        let comp = Component::from_hex("<#123456>Tag Hex");
        assert_eq!(comp.spans.len(), 1);
        assert_eq!(comp.spans[0].text, "Tag Hex");
        assert_eq!(
            comp.spans[0].style.color,
            Some(TextColor::rgb(0x12, 0x34, 0x56))
        );
    }

    #[test]
    fn test_mini_message() {
        let comp = Component::from_mini_message("<red>Hello <bold><blue>World</blue></bold></red>");
        assert_eq!(comp.spans.len(), 2);
        assert_eq!(comp.spans[0].text, "Hello ");
        assert_eq!(comp.spans[0].style.color, Some(TextColor::RED));
        assert_eq!(comp.spans[1].text, "World");
        assert_eq!(comp.spans[1].style.color, Some(TextColor::BLUE));
        assert!(comp.spans[1].style.bold);
    }

    #[test]
    fn test_mini_message_gradient() {
        let comp = Component::from_mini_message("<gradient:#ff0000:#0000ff>ABC</gradient>");
        assert_eq!(comp.spans.len(), 3);
        assert_eq!(comp.spans[0].text, "A");
        assert_eq!(comp.spans[0].style.color, Some(TextColor::rgb(255, 0, 0)));
        assert_eq!(comp.spans[1].text, "B");
        assert_eq!(comp.spans[1].style.color, Some(TextColor::rgb(127, 0, 127)));
        assert_eq!(comp.spans[2].text, "C");
        assert_eq!(comp.spans[2].style.color, Some(TextColor::rgb(0, 0, 255)));
    }

    #[test]
    fn test_json_serialization() {
        let comp = Component::from_mini_message("Hello <gold><bold>Text</bold></gold>");
        let json = comp.to_json_value();
        assert_eq!(json["text"], "");
        assert_eq!(json["extra"][0]["text"], "Hello ");
        assert_eq!(json["extra"][1]["text"], "Text");
        assert_eq!(json["extra"][1]["color"], "#ffaa00");
        assert_eq!(json["extra"][1]["bold"], true);
    }

    #[test]
    fn test_aliases_st_u() {
        let comp = Component::from_mini_message("<st>Strike</st> and <u>Underline</u>");
        assert_eq!(comp.spans.len(), 3);
        assert_eq!(comp.spans[0].text, "Strike");
        assert!(comp.spans[0].style.strikethrough);
        assert_eq!(comp.spans[1].text, " and ");
        assert_eq!(comp.spans[2].text, "Underline");
        assert!(comp.spans[2].style.underlined);
    }

    #[test]
    fn test_click_and_hover() {
        let comp = Component::from_mini_message(
            "<click:run_command:/help><hover:show_text:'Click for help'>Help</hover></click>",
        );
        assert_eq!(comp.spans.len(), 1);
        assert_eq!(comp.spans[0].text, "Help");
        assert_eq!(
            comp.spans[0].style.click_event,
            Some(ClickAction::RunCommand("/help".to_string()))
        );
        assert_eq!(
            comp.spans[0].style.hover_text,
            Some("Click for help".to_string())
        );

        let json = comp.to_json_value();
        assert_eq!(json["click_event"]["action"], "run_command");
        assert_eq!(json["click_event"]["command"], "/help");
        assert_eq!(json["hover_event"]["action"], "show_text");
    }

    #[test]
    fn test_hover_with_nested_tags() {
        let comp = Component::from_mini_message(
            r#"<hover:show_text:"<white>Indok: <red>asd\n<gray>Idő: 1h">lenémította</hover>"#,
        );
        assert_eq!(comp.spans.len(), 1);
        assert_eq!(comp.spans[0].text, "lenémította");
        assert_eq!(
            comp.spans[0].style.hover_text,
            Some("<white>Indok: <red>asd\n<gray>Idő: 1h".to_string())
        );
    }

    #[test]
    fn test_newline_tags() {
        let comp = Component::from_mini_message("Sor 1<newline>Sor 2<br>Sor 3");
        assert_eq!(comp.to_plain_text(), "Sor 1\nSor 2\nSor 3");
    }

    #[test]
    fn test_smart_parse_mixed_legacy_and_minimessage() {
        let comp = Component::smart_parse("&c&lTULAJ <gold>Tag</gold> Tom & Jerry &#112233Hex");
        assert_eq!(comp.spans[0].text, "TULAJ ");
        assert_eq!(comp.spans[0].style.color, Some(TextColor::RED));
        assert!(comp.spans[0].style.bold);

        assert_eq!(comp.spans[1].text, "Tag");
        assert_eq!(comp.spans[1].style.color, Some(TextColor::GOLD));

        assert_eq!(comp.spans[2].text, " Tom & Jerry ");

        assert_eq!(comp.spans[3].text, "Hex");
        assert_eq!(
            comp.spans[3].style.color,
            Some(TextColor::rgb(0x11, 0x22, 0x33))
        );
    }
}
